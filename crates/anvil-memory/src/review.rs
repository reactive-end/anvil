//! What a review of the memory should look at: records the code has left behind, and records that say
//! the same twice. It only lists; whether a record is still true takes reading it and the code.

use std::path::Path;

use rustc_hash::{FxHashMap, FxHashSet};
use serde::Serialize;

use crate::model::{MemoryKind, Observation};
use crate::quotes::broken_quote;
use anvil_core::traits::FreshnessState;

/// Percentage of common words from which two records are worth comparing.
const REPEATED_FROM: usize = 35;
/// Shorter words say little about what a record is about.
const MIN_WORD: usize = 4;

/// The commits of the repository, as far as the review needs them.
#[derive(Debug, Default)]
pub struct Commits {
    /// Times of every commit, in milliseconds, oldest first.
    pub all: Vec<i64>,
    /// Times of the commits that touched each repo-relative file.
    pub by_file: FxHashMap<String, Vec<i64>>,
}

/// A record whose evidence changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LeftBehind {
    pub topic_key: String,
    pub title: String,
    pub why: String,
    /// Commits to its files since; the evidence of a record without any is gone or marked.
    pub commits: usize,
}

/// Two records with much the same words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Repeated {
    pub topic_key: String,
    pub other: String,
    /// Percentage of the shorter record's words that the other one has too.
    pub common: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Review {
    pub checked: usize,
    /// The ones whose evidence is gone first, then by how much their files changed.
    pub left_behind: Vec<LeftBehind>,
    pub repeated: Vec<Repeated>,
    /// Keys of the records linked to no file, symbol, or quote: nothing tells when they stop being
    /// true.
    pub unlinked: Vec<String>,
}

/// Reviews decisions, gotchas, and domain facts. Session records tell what was done, which stays
/// true, so they are left out.
pub fn review(records: &[Observation], root: &Path, commits: &Commits) -> Review {
    let records: Vec<&Observation> =
        records.iter().filter(|record| record.kind != MemoryKind::Session).collect();
    let mut left_behind: Vec<LeftBehind> =
        records.iter().filter_map(|record| evidence_change(record, root, commits)).collect();
    left_behind.sort_by_key(|found| (found.commits > 0, std::cmp::Reverse(found.commits)));
    let unlinked = records.iter().filter(|r| {
        r.related_files.is_empty() && r.related_symbols.is_empty() && r.quotes.is_empty()
    });
    Review {
        checked: records.len(),
        left_behind,
        repeated: repeated(&records),
        unlinked: unlinked.map(|record| record.topic_key.clone()).collect(),
    }
}

fn evidence_change(record: &Observation, root: &Path, commits: &Commits) -> Option<LeftBehind> {
    let found = |why: String, commits: usize| {
        Some(LeftBehind {
            topic_key: record.topic_key.clone(),
            title: record.title.clone(),
            why,
            commits,
        })
    };
    if let Some(why) = broken_quote(root, &record.quotes) {
        return found(why, 0);
    }
    if record.freshness == FreshnessState::Stale {
        return found(record.freshness_reason.clone().unwrap_or_default(), 0);
    }
    // A quote that still holds is better evidence than how often its file changed.
    if !record.quotes.is_empty() {
        return None;
    }
    // The first commit after a record is saved usually holds the work the record is about.
    let own = commits.all.iter().find(|at| **at > record.updated_at)?;
    let changes = |file: &String| {
        let times = commits.by_file.get(file).map(Vec::as_slice).unwrap_or_default();
        times.iter().filter(|at| *at > own).count()
    };
    let (file, count) =
        record.related_files.iter().map(|file| (file, changes(file))).max_by_key(|(_, n)| *n)?;
    if count == 0 {
        return None;
    }
    let plural = if count == 1 { "" } else { "s" };
    found(format!("`{file}` changed in {count} commit{plural} since it was saved"), count)
}

fn repeated(records: &[&Observation]) -> Vec<Repeated> {
    let words: Vec<FxHashSet<String>> = records
        .iter()
        .map(|r| words_of(&format!("{} {} {}", r.title, r.what, r.learned)))
        .collect();
    let mut found = Vec::new();
    for (at, record) in records.iter().enumerate() {
        for (other, theirs) in records.iter().zip(&words).skip(at + 1) {
            let common = words[at].intersection(theirs).count();
            let smaller = words[at].len().min(theirs.len());
            if smaller == 0 {
                continue;
            }
            let common = common * 100 / smaller;
            if common >= REPEATED_FROM {
                found.push(Repeated {
                    topic_key: record.topic_key.clone(),
                    other: other.topic_key.clone(),
                    common,
                });
            }
        }
    }
    found.sort_by_key(|pair| std::cmp::Reverse(pair.common));
    found
}

fn words_of(text: &str) -> FxHashSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() >= MIN_WORD)
        .map(str::to_lowercase)
        .collect()
}
