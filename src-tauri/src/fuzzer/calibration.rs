//! Auto-calibration: before the scan, request a few random paths that can't
//! exist, learn what the target answers for "nothing here", and hide results
//! that look the same. It catches what a status filter can't: a site that
//! redirects every path to its login page, or answers 200 with a "not found"
//! page.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

use super::engine::FuzzResult;
use super::request::FUZZ_KEYWORD;

const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";

/// Random words that no real site should serve. Each has a different length,
/// so a page that echoes the path back changes size between probes while its
/// word count stays the same, and the baseline keeps only what stayed fixed.
pub fn probe_words() -> Vec<String> {
    let seed = RandomState::new();
    [10usize, 14, 18]
        .iter()
        .enumerate()
        .map(|(i, &len)| {
            let mut word = String::with_capacity(len);
            let mut round = 0u64;
            while word.len() < len {
                let mut hasher = seed.build_hasher();
                hasher.write_usize(i);
                hasher.write_u64(round);
                round += 1;
                let mut bits = hasher.finish();
                for _ in 0..12 {
                    if word.len() == len {
                        break;
                    }
                    word.push(ALPHABET[(bits % ALPHABET.len() as u64) as usize] as char);
                    bits /= ALPHABET.len() as u64;
                }
            }
            word
        })
        .collect()
}

/// What the target answers for a path that doesn't exist. Only the fields
/// that were the same in every probe are set, and a result has to match all
/// of them to be hidden, so in doubt a result stays visible.
#[derive(Debug, Clone, PartialEq)]
pub struct Baseline {
    status: u16,
    location: LocationRule,
    size: Option<u64>,
    words: Option<u64>,
    lines: Option<u64>,
}

/// Where the "not found" answer redirects.
#[derive(Debug, Clone, PartialEq)]
enum LocationRule {
    /// No Location header.
    None,
    /// The same target for every path, e.g. "/login".
    Exact(String),
    /// A target that contains the requested path: kept with the word
    /// replaced by FUZZ, so "/login?next=/x7k2" and "/login?next=/admin"
    /// compare equal.
    WithWord(String),
}

impl LocationRule {
    fn learn(answered: &[&FuzzResult]) -> Option<Self> {
        let first = answered[0];
        let Some(location) = &first.location else {
            return answered.iter().all(|r| r.location.is_none()).then_some(Self::None);
        };
        // Exact first: replacing the word in "/login" would turn a probe
        // that never appears in it into nothing, but a real word like "log"
        // into "/FUZZin", which then no longer matches.
        if answered.iter().all(|r| r.location.as_ref() == Some(location)) {
            return Some(Self::Exact(location.clone()));
        }
        let pattern = with_word_replaced(first)?;
        answered
            .iter()
            .all(|r| with_word_replaced(r).as_ref() == Some(&pattern))
            .then_some(Self::WithWord(pattern))
    }

    fn matches(&self, r: &FuzzResult) -> bool {
        match self {
            Self::None => r.location.is_none(),
            Self::Exact(location) => r.location.as_ref() == Some(location),
            Self::WithWord(pattern) => with_word_replaced(r).as_ref() == Some(pattern),
        }
    }

    fn describe(&self) -> Option<&str> {
        match self {
            Self::None => None,
            Self::Exact(l) | Self::WithWord(l) => Some(l),
        }
    }
}

/// The Location header with the requested word replaced by FUZZ, if the
/// header contains the word at all.
fn with_word_replaced(r: &FuzzResult) -> Option<String> {
    let location = r.location.as_ref()?;
    (!r.word.is_empty() && location.contains(&r.word)).then(|| location.replace(&r.word, FUZZ_KEYWORD))
}

/// The outcome shown to the user: a baseline, or why there isn't one.
pub enum Calibration {
    Ready(Baseline),
    Failed(String),
}

impl Calibration {
    pub fn from_probes(probes: &[FuzzResult]) -> Self {
        let answered: Vec<&FuzzResult> = probes.iter().filter(|r| r.error.is_none()).collect();
        if answered.len() < 2 {
            let reason = probes
                .iter()
                .find_map(|r| r.error.clone())
                .unwrap_or_else(|| "אין תשובה".into());
            return Self::Failed(format!("כיול נכשל: הבקשות לנתיבים אקראיים לא הצליחו ({reason})."));
        }
        let first = answered[0];
        let inconsistent = || {
            Self::Failed("כיול: התשובות לנתיבים אקראיים לא היו עקביות, ולכן לא הוסתר דבר.".into())
        };
        if answered.iter().any(|r| r.status != first.status) {
            return inconsistent();
        }
        let Some(location) = LocationRule::learn(&answered) else {
            return inconsistent();
        };
        let same = |field: fn(&FuzzResult) -> u64| {
            let value = field(first);
            answered.iter().all(|r| field(r) == value).then_some(value)
        };
        let baseline = Baseline {
            status: first.status,
            location,
            size: same(|r| r.size),
            words: same(|r| r.words),
            lines: same(|r| r.lines),
        };
        // Status alone would hide every result with that status, real ones too.
        if baseline.size.is_none() && baseline.words.is_none() && baseline.lines.is_none() {
            return inconsistent();
        }
        Self::Ready(baseline)
    }

    pub fn baseline(&self) -> Option<&Baseline> {
        match self {
            Self::Ready(b) => Some(b),
            Self::Failed(_) => None,
        }
    }

    /// One line for the UI, in Hebrew like the rest of it.
    pub fn describe(&self) -> String {
        match self {
            Self::Failed(reason) => reason.clone(),
            Self::Ready(b) => {
                let mut text = format!("כיול: מוסתרות תשובות {}", b.status);
                if let Some(location) = b.location.describe() {
                    text += &format!(" שמפנות ל-{location}");
                }
                if let Some(size) = b.size {
                    text += &format!(" בגודל {size} בתים");
                } else if let Some(words) = b.words {
                    text += &format!(" עם {words} מילים");
                } else if let Some(lines) = b.lines {
                    text += &format!(" עם {lines} שורות");
                }
                text + ", כמו התשובה לנתיב שלא קיים."
            }
        }
    }
}

impl Baseline {
    pub fn matches(&self, r: &FuzzResult) -> bool {
        r.error.is_none()
            && r.status == self.status
            && self.location.matches(r)
            && self.size.map_or(true, |v| v == r.size)
            && self.words.map_or(true, |v| v == r.words)
            && self.lines.map_or(true, |v| v == r.lines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response(word: &str, status: u16, location: Option<&str>, size: u64, words: u64) -> FuzzResult {
        FuzzResult {
            word: word.into(),
            url: format!("http://127.0.0.1/{word}"),
            status,
            size,
            words,
            lines: 1,
            duration_ms: 1,
            location: location.map(Into::into),
            error: None,
        }
    }

    #[test]
    fn probe_words_are_random_and_of_different_lengths() {
        let a = probe_words();
        let b = probe_words();
        assert_eq!(a.iter().map(String::len).collect::<Vec<_>>(), [10, 14, 18]);
        assert!(a.iter().all(|w| w.bytes().all(|c| ALPHABET.contains(&c))));
        assert_ne!(a, b);
    }

    #[test]
    fn catch_all_login_redirect_is_hidden_but_other_redirects_are_not() {
        let probes = [
            response("aaaaaaaaaa", 302, Some("/login"), 0, 0),
            response("bbbbbbbbbbbbbb", 302, Some("/login"), 0, 0),
            response("cccccccccccccccccc", 302, Some("/login"), 0, 0),
        ];
        let calibration = Calibration::from_probes(&probes);
        let baseline = calibration.baseline().expect("calibrated");
        assert!(calibration.describe().contains("/login"));

        assert!(baseline.matches(&response("admin", 302, Some("/login"), 0, 0)));
        // Words that happen to appear in the redirect target itself.
        assert!(baseline.matches(&response("log", 302, Some("/login"), 0, 0)));
        assert!(baseline.matches(&response("login", 302, Some("/login"), 0, 0)));
        // A directory answering with a trailing-slash redirect is a finding.
        assert!(!baseline.matches(&response("backup", 302, Some("/backup/"), 0, 0)));
        assert!(!baseline.matches(&response("robots.txt", 200, None, 120, 9)));
    }

    #[test]
    fn a_page_echoing_the_path_is_matched_by_its_word_count() {
        // "Not found: /<word>" grows with the word, but has the same words.
        let probes = [
            response("aaaaaaaaaa", 200, None, 30, 3),
            response("bbbbbbbbbbbbbb", 200, None, 34, 3),
            response("cccccccccccccccccc", 200, None, 38, 3),
        ];
        let calibration = Calibration::from_probes(&probes);
        let baseline = calibration.baseline().expect("calibrated");
        assert!(baseline.matches(&response("anything", 200, None, 28, 3)));
        assert!(!baseline.matches(&response("admin", 200, None, 900, 120)));

        // The word is replaced in the redirect target, so these compare equal.
        let redirects = [
            response("aaaaaaaaaa", 302, Some("/login?next=/aaaaaaaaaa"), 0, 0),
            response("bbbbbbbbbbbbbb", 302, Some("/login?next=/bbbbbbbbbbbbbb"), 0, 0),
        ];
        let calibration = Calibration::from_probes(&redirects);
        let baseline = calibration.baseline().expect("calibrated");
        assert!(baseline.matches(&response("admin", 302, Some("/login?next=/admin"), 0, 0)));
    }

    #[test]
    fn unstable_or_failed_probes_hide_nothing() {
        let mixed = [
            response("aaaaaaaaaa", 404, None, 10, 2),
            response("bbbbbbbbbbbbbb", 200, None, 10, 2),
        ];
        assert!(Calibration::from_probes(&mixed).baseline().is_none());

        let all_different = [
            response("aaaaaaaaaa", 200, None, 10, 2),
            response("bbbbbbbbbbbbbb", 200, None, 20, 4),
        ];
        let mut lines_differ = all_different.clone();
        lines_differ[1].lines = 2;
        assert!(Calibration::from_probes(&lines_differ).baseline().is_none());

        let mut failed = response("aaaaaaaaaa", 0, None, 0, 0);
        failed.error = Some("Connection failed".into());
        let calibration = Calibration::from_probes(&[failed.clone(), failed]);
        assert!(calibration.baseline().is_none());
        assert!(calibration.describe().contains("Connection failed"));
    }
}
