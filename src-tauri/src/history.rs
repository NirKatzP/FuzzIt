//! Audit log of the scans that were started: the target URL and when, and
//! nothing about the results.

use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScanRecord {
    pub url: String,
    /// Milliseconds since the Unix epoch, so the UI can format it in local time.
    pub started_at: u64,
}

/// Stored as JSON Lines, one record per line, only ever appended to: a crash
/// mid-write can cost at most the last line, and reading skips any line that
/// doesn't parse instead of losing the whole history.
pub struct ScanHistory {
    path: PathBuf,
    write_lock: Mutex<()>,
}

impl ScanHistory {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            write_lock: Mutex::new(()),
        }
    }

    pub fn record(&self, url: &str) -> Result<ScanRecord, String> {
        let record = ScanRecord {
            url: url.to_string(),
            started_at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or_default(),
        };
        let line = serde_json::to_string(&record).map_err(|e| e.to_string())?;

        let _guard = self.write_lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
        }
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .map_err(|e| format!("Could not open {}: {e}", self.path.display()))?;
        writeln!(file, "{line}").map_err(|e| format!("Could not write {}: {e}", self.path.display()))?;
        Ok(record)
    }

    /// Newest first. No file yet just means no scans yet.
    pub fn list(&self) -> Result<Vec<ScanRecord>, String> {
        let file = match fs::File::open(&self.path) {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(format!("Could not read {}: {e}", self.path.display())),
        };
        let mut records: Vec<ScanRecord> = BufReader::new(file)
            .lines()
            .map_while(Result::ok)
            .filter_map(|line| serde_json::from_str(&line).ok())
            .collect();
        records.reverse();
        Ok(records)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_history(name: &str) -> (ScanHistory, PathBuf) {
        let dir = std::env::temp_dir().join(format!("fuzzit-history-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("nested").join("scan-history.jsonl");
        (ScanHistory::new(path), dir)
    }

    #[test]
    fn no_file_means_no_history() {
        let (history, dir) = temp_history("empty");
        assert_eq!(history.list(), Ok(Vec::new()));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn records_are_listed_newest_first() {
        let (history, dir) = temp_history("order");
        let first = history.record("http://127.0.0.1:8080/FUZZ").unwrap();
        let second = history.record("https://example.com/api/FUZZ").unwrap();

        let listed = history.list().unwrap();
        assert_eq!(listed, vec![second.clone(), first.clone()]);
        assert!(second.started_at >= first.started_at);
        assert!(first.started_at > 0);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_damaged_line_does_not_lose_the_rest() {
        let (history, dir) = temp_history("damaged");
        history.record("http://127.0.0.1/a/FUZZ").unwrap();
        // As if the app crashed halfway through writing a line.
        let mut file = OpenOptions::new().append(true).open(&history.path).unwrap();
        write!(file, "{{\"url\":\"http://127.0.0.1/b").unwrap();
        drop(file);

        let listed = history.list().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].url, "http://127.0.0.1/a/FUZZ");
        let _ = fs::remove_dir_all(dir);
    }
}
