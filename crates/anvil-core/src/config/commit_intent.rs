//! `commit_intent` section of `.harness/config.json`: when a commit must say how many files it
//! removes (see [`crate::commit_intent`]).

use serde::{Deserialize, Serialize};

/// Removed files from which a commit message must state the count.
const DEFAULT_MASS_DELETIONS: usize = 20;

/// Settings of the commit intent check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CommitIntentConfig {
    /// Off: commits are never compared with their message.
    pub enabled: bool,
    /// A commit that removes this many files must say so in its message.
    pub mass_deletions: usize,
}

impl Default for CommitIntentConfig {
    fn default() -> Self {
        Self { enabled: true, mass_deletions: DEFAULT_MASS_DELETIONS }
    }
}

impl CommitIntentConfig {
    /// `true` when nothing was changed, so the section is left out of the saved file.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
