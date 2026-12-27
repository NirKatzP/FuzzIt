use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The token the user places in the URL, a header value, or the body to
/// mark where each wordlist entry gets substituted in — same convention
/// ffuf itself uses, so anyone who already knows ffuf can use this tool
/// without relearning a syntax.
pub const FUZZ_KEYWORD: &str = "FUZZ";

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FuzzConfig {
    pub url: String,
    pub method: String,
    pub headers: HashMap<String, String>,
    pub body: Option<String>,
    pub concurrency: usize,
    pub timeout_ms: u64,
    pub follow_redirects: bool,
    /// Optional per-request delay in ms (politeness / rate limiting). 0 = off.
    pub delay_ms: u64,
    /// Cap on requests sent per minute across the whole run, whatever the
    /// concurrency or the target's response time. 0 = no cap.
    #[serde(default)]
    pub rate_per_minute: u32,
}

/// Checks the target URL once, before any request goes out. Without this a
/// URL missing its scheme ("example.com/FUZZ") fails every single request
/// with the same "relative URL without a base" error, filling the table with
/// identical error rows instead of saying once what's wrong. The messages are
/// shown as-is in the (Hebrew) UI.
pub fn validate_target(config: &FuzzConfig) -> Result<(), String> {
    const EXAMPLE: &str = "https://example.com/FUZZ";
    let url = config.url.trim();
    if url.is_empty() {
        return Err(format!("לא הוזנה כתובת יעד. לדוגמה: {EXAMPLE}"));
    }
    let needs_scheme = || format!("הכתובת חייבת להתחיל ב-http:// או ב-https://. לדוגמה: {EXAMPLE}");
    if !url.contains("://") {
        return Err(needs_scheme());
    }
    match reqwest::Url::parse(&url.replace(FUZZ_KEYWORD, "fuzzit")) {
        Ok(parsed) if matches!(parsed.scheme(), "http" | "https") && parsed.has_host() => {}
        Ok(_) => return Err(needs_scheme()),
        Err(e) => return Err(format!("כתובת היעד לא תקינה ({e}).")),
    }
    // Without FUZZ anywhere, every request in the run would be the same one.
    let in_headers = config.headers.values().any(|v| v.contains(FUZZ_KEYWORD));
    let in_body = config.body.as_deref().is_some_and(|b| b.contains(FUZZ_KEYWORD));
    if !url.contains(FUZZ_KEYWORD) && !in_headers && !in_body {
        return Err(format!(
            "המילה FUZZ לא מופיעה בכתובת, ב-headers או בגוף הבקשה, ולכן כל הבקשות יהיו זהות. \
             יש לכתוב FUZZ במקום שבו תיכנס כל מילה מהרשימה. לדוגמה: {EXAMPLE}"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(url: &str) -> FuzzConfig {
        serde_json::from_value(serde_json::json!({
            "url": url, "method": "GET", "headers": {}, "body": null,
            "concurrency": 1, "timeout_ms": 1000, "follow_redirects": false, "delay_ms": 0,
        }))
        .unwrap()
    }

    #[test]
    fn accepts_http_and_https_targets() {
        for url in [
            "https://example.com/FUZZ",
            "http://127.0.0.1:8080/FUZZ",
            "https://FUZZ.example.com/",
            "  https://example.com/?q=FUZZ  ",
        ] {
            assert_eq!(validate_target(&config(url)), Ok(()), "{url}");
        }
    }

    #[test]
    fn rejects_targets_that_would_fail_every_request() {
        for url in ["", "   ", "example.com/FUZZ", "/FUZZ", "ftp://example.com/FUZZ", "https://", "http://exa mple.com/"] {
            assert!(validate_target(&config(url)).is_err(), "{url:?} accepted");
        }
        assert!(validate_target(&config("example.com/FUZZ")).unwrap_err().contains("http://"));
    }

    #[test]
    fn requires_fuzz_somewhere_in_the_request() {
        let err = validate_target(&config("https://example.com")).unwrap_err();
        assert!(err.contains("FUZZ"), "{err}");
        // Lower case is not the keyword.
        assert!(validate_target(&config("https://example.com/fuzz")).is_err());

        let mut in_header = config("https://example.com/");
        in_header.headers.insert("Host".into(), "FUZZ.example.com".into());
        assert_eq!(validate_target(&in_header), Ok(()));

        let mut in_body = config("https://example.com/login");
        in_body.body = Some("user=admin&pass=FUZZ".into());
        assert_eq!(validate_target(&in_body), Ok(()));
    }
}

/// A request with FUZZ already substituted in every field that can carry it.
pub struct BuiltRequest {
    pub url: String,
    pub headers: HashMap<String, String>,
    pub body: Option<String>,
}

/// Decision: one substitution pass over url + headers + body, instead of
/// separate "directory fuzzing mode" / "parameter fuzzing mode" / "vhost
/// fuzzing mode" code paths. Putting FUZZ in the URL path gives directory
/// and file fuzzing; putting it in a header value (e.g. the Host header)
/// gives vhost fuzzing; putting it in the body or a query-string header
/// gives parameter fuzzing. One engine, three use cases, because the
/// *mechanism* is identical — only where the user types FUZZ changes.
pub fn build_request(config: &FuzzConfig, word: &str) -> BuiltRequest {
    let url = config.url.replace(FUZZ_KEYWORD, word);
    let mut headers: HashMap<String, String> = config
        .headers
        .iter()
        .map(|(k, v)| (k.clone(), v.replace(FUZZ_KEYWORD, word)))
        .collect();
    let body = config
        .body
        .as_ref()
        .filter(|b| !b.is_empty())
        .map(|b| b.replace(FUZZ_KEYWORD, word));

    // Without a Content-Type most servers won't parse the body at all, which
    // silently turns parameter fuzzing into a no-op. A user-supplied header
    // always wins; otherwise guess from the body's shape.
    if let Some(b) = &body {
        if !headers.keys().any(|k| k.eq_ignore_ascii_case("content-type")) {
            let trimmed = b.trim_start();
            let content_type = if trimmed.starts_with('{') || trimmed.starts_with('[') {
                "application/json"
            } else {
                "application/x-www-form-urlencoded"
            };
            headers.insert("Content-Type".into(), content_type.into());
        }
    }

    BuiltRequest { url, headers, body }
}
