use serde::{Deserialize, Serialize};

use super::engine::FuzzResult;

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct FilterConfig {
    pub exclude_status: Vec<u16>,
    /// Empty = include every status except whatever is excluded above.
    pub include_status: Vec<u16>,
    pub exclude_size: Vec<u64>,
    pub exclude_words: Vec<u64>,
    pub exclude_lines: Vec<u64>,
    /// Hide results that carry an error (timeout, refused connection, ...).
    #[serde(default)]
    pub hide_errors: bool,
    /// Probe a few random paths first and hide responses that look like
    /// theirs (see `calibration`).
    #[serde(default)]
    pub auto_calibrate: bool,
}

impl FilterConfig {
    /// Decision: filtering happens in the backend, on the full result,
    /// before it's ever sent to the UI — not as a client-side table filter
    /// over an already-fetched result set. With large wordlists that keeps
    /// the frontend from ever having to hold (or re-render) thousands of
    /// rows the user has already said they don't want to see.
    pub fn matches(&self, r: &FuzzResult) -> bool {
        if self.hide_errors && r.error.is_some() {
            return false;
        }
        if !self.include_status.is_empty() && !self.include_status.contains(&r.status) {
            return false;
        }
        if self.exclude_status.contains(&r.status) {
            return false;
        }
        if self.exclude_size.contains(&r.size) {
            return false;
        }
        if self.exclude_words.contains(&r.words) {
            return false;
        }
        if self.exclude_lines.contains(&r.lines) {
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(status: u16, error: Option<&str>) -> FuzzResult {
        FuzzResult {
            word: "w".into(),
            url: "http://127.0.0.1/w".into(),
            status,
            size: 0,
            words: 0,
            lines: 0,
            duration_ms: 0,
            location: None,
            error: error.map(Into::into),
        }
    }

    #[test]
    fn hide_errors_drops_only_failed_requests() {
        let filters = FilterConfig { hide_errors: true, ..Default::default() };
        assert!(filters.matches(&result(200, None)));
        assert!(filters.matches(&result(500, None)));
        assert!(!filters.matches(&result(0, Some("Connection failed"))));
        assert!(!filters.matches(&result(200, Some("Response body could not be read"))));

        // Off by default, so failures stay visible unless asked otherwise.
        assert!(FilterConfig::default().matches(&result(0, Some("Connection failed"))));
    }
}
