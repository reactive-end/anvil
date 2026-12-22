//! What each test file did on which code (`.harness/.state/test_history.json`): a file that both
//! passed and failed on the same code is unstable, whoever changed what.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::fs_util::{STATE_LOCK_TIMEOUT_MS, atomic_write, with_file_lock};

const STATE_FILE: &str = ".harness/.state/test_history.json";
const LOCK_FILE: &str = ".harness/.state/test_history.lock";
/// Runs remembered of each file.
const MAX_RUNS: usize = 12;
/// Files remembered; past it the ones that ran longest ago are dropped.
const MAX_FILES: usize = 400;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Run {
    /// Key of the code the test ran on.
    code: String,
    passed: bool,
    at_ms: i64,
}

/// The recorded runs of each test file, oldest first.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestHistory {
    #[serde(default)]
    files: BTreeMap<String, Vec<Run>>,
}

impl TestHistory {
    pub fn load(root: &Path) -> Self {
        std::fs::read_to_string(root.join(STATE_FILE))
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    /// Whether `file` both passed and failed on the same code, other than `current`: what happens
    /// on the code being judged is no proof against itself.
    pub fn was_unstable_before(&self, file: &str, current: &str) -> bool {
        let runs = self.files.get(file).map(Vec::as_slice).unwrap_or_default();
        runs.iter()
            .filter(|run| run.code != current && !run.passed)
            .any(|failed| runs.iter().any(|other| other.passed && other.code == failed.code))
    }

    /// When `file` last failed, for running the likeliest failures first.
    pub fn last_failure(&self, file: &str) -> Option<i64> {
        self.files.get(file)?.iter().filter(|run| !run.passed).map(|run| run.at_ms).max()
    }

    fn add(&mut self, file: &str, run: Run) {
        // Passing is the norm: only a file that failed once is worth following.
        if run.passed && !self.files.contains_key(file) {
            return;
        }
        let runs = self.files.entry(file.to_owned()).or_default();
        runs.push(run);
        let extra = runs.len().saturating_sub(MAX_RUNS);
        runs.drain(..extra);
    }

    fn trim(&mut self) {
        while self.files.len() > MAX_FILES {
            let oldest = self
                .files
                .iter()
                .min_by_key(|(_, runs)| runs.last().map(|run| run.at_ms))
                .map(|(file, _)| file.clone());
            let Some(oldest) = oldest else { return };
            self.files.remove(&oldest);
        }
    }
}

/// Records how each file did on the code `code` names.
pub fn record(root: &Path, code: &str, results: &[(String, bool)], at_ms: i64) -> Result<()> {
    if results.is_empty() {
        return Ok(());
    }
    with_file_lock(&root.join(LOCK_FILE), STATE_LOCK_TIMEOUT_MS, || {
        let before = TestHistory::load(root);
        let mut history = before.clone();
        for (file, passed) in results {
            history.add(file, Run { code: code.to_owned(), passed: *passed, at_ms });
        }
        if history == before {
            return Ok(());
        }
        history.trim();
        atomic_write(&root.join(STATE_FILE), serde_json::to_string(&history)?.as_bytes())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(root: &Path, code: &str, passed: bool, at_ms: i64) {
        record(root, code, &[("tests/a.py".to_owned(), passed)], at_ms).expect("record");
    }

    #[test]
    fn a_file_that_passed_and_failed_on_the_same_earlier_code_is_unstable() {
        let dir = tempfile::tempdir().expect("tmp");
        let root = dir.path();
        note(root, "one", true, 1);
        assert_eq!(TestHistory::load(root), TestHistory::default(), "passing is not news");
        note(root, "one", false, 2);
        note(root, "two", true, 3);
        let history = TestHistory::load(root);
        assert!(!history.was_unstable_before("tests/a.py", "three"), "two different codes");
        assert_eq!(history.last_failure("tests/a.py"), Some(2));
        assert_eq!(history.last_failure("tests/b.py"), None);

        note(root, "one", true, 4);
        let history = TestHistory::load(root);
        assert!(history.was_unstable_before("tests/a.py", "three"));
        assert!(!history.was_unstable_before("tests/a.py", "one"), "no proof against itself");
    }

    #[test]
    fn the_record_stays_small() {
        let dir = tempfile::tempdir().expect("tmp");
        let root = dir.path();
        for at in 0..30 {
            note(root, "one", false, at);
        }
        let many: Vec<(String, bool)> =
            (0..MAX_FILES + 5).map(|n| (format!("tests/{n}.py"), false)).collect();
        record(root, "one", &many, 100).expect("record");
        let history = TestHistory::load(root);
        assert_eq!(history.files.len(), MAX_FILES);
        assert!(!history.files.contains_key("tests/a.py"), "the oldest goes first");
        assert!(history.files.values().all(|runs| runs.len() <= MAX_RUNS));
    }
}
