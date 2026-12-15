//! What a piece of work changed, counted from the last commit made before it began. Counting from
//! `HEAD` would find nothing once the work is committed.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use anvil_core::git::working_tree_status;
use chrono::{DateTime, Utc};

use crate::git;

/// Fingerprints of each file's lines when its concept was last refreshed. Work often stays
/// uncommitted over several turns: what was documented in one is not a change in the next.
pub type Documented = BTreeMap<String, Vec<u32>>;

/// The fingerprints of the lines `file` has now, whatever its line endings.
pub fn line_prints(root: &Path, file: &str) -> Vec<u32> {
    let text = std::fs::read_to_string(root.join(file)).unwrap_or_default();
    text.lines()
        .map(|line| {
            let hash = blake3::hash(line.trim_end().as_bytes());
            let [a, b, c, d, ..] = *hash.as_bytes();
            u32::from_le_bytes([a, b, c, d])
        })
        .collect()
}

/// Lines only one of the two versions has, wherever they are.
fn differing(before: &[u32], now: &[u32]) -> usize {
    let mut balance: HashMap<u32, i64> = HashMap::new();
    for print in now {
        *balance.entry(*print).or_default() += 1;
    }
    for print in before {
        *balance.entry(*print).or_default() -= 1;
    }
    balance.values().map(|n| usize::try_from(n.unsigned_abs()).unwrap_or(usize::MAX)).sum()
}

/// Changed lines and new files of the repository since the work began.
#[derive(Debug, Default)]
pub struct Changes {
    /// Added plus removed lines of the tracked files that differ.
    lines: HashMap<String, usize>,
    new: BTreeSet<String>,
    /// There is nothing to compare with (no commit before the work, or no git): all code is new.
    all_new: bool,
}

impl Changes {
    /// Changes since the last commit made before `since`, or since `HEAD` without a start time.
    pub fn since(root: &Path, since: Option<DateTime<Utc>>) -> Self {
        let base = match since {
            Some(at) => git::commit_at(root, at),
            None => git::head_short(root),
        };
        let Some(lines) = base.as_deref().and_then(|base| git::line_counts(root, base)) else {
            return Self { all_new: true, ..Self::default() };
        };
        let mut new = base.map(|base| git::added_since(root, &base)).unwrap_or_default();
        new.extend(working_tree_status(root).map(|status| status.untracked).unwrap_or_default());
        Self { lines, new, all_new: false }
    }

    /// `true` when `file` did not exist when the work began.
    pub fn is_new(&self, file: &str) -> bool {
        self.all_new || self.new.contains(file)
    }

    /// Added plus removed lines of `files`; a new file counts all its lines.
    pub fn lines(&self, root: &Path, files: &[String]) -> usize {
        files.iter().map(|file| self.lines_of(root, file)).sum()
    }

    /// Like [`Changes::lines`], leaving out what `documented` already covers.
    pub fn undocumented_lines(
        &self,
        root: &Path,
        files: &[String],
        documented: &Documented,
    ) -> usize {
        let count = |file: &String| {
            let changed = self.lines_of(root, file);
            match documented.get(file) {
                Some(before) => changed.min(differing(before, &line_prints(root, file))),
                None => changed,
            }
        };
        files.iter().map(count).sum()
    }

    fn lines_of(&self, root: &Path, file: &str) -> usize {
        if self.is_new(file) {
            return std::fs::read_to_string(root.join(file)).map_or(0, |text| text.lines().count());
        }
        self.lines.get(file).copied().unwrap_or(0)
    }
}
