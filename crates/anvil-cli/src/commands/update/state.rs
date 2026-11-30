//! `~/.anvil/update-state.json`: when Anvil last looked for a release, what it found, and an
//! update installed in the background that the next session should hear about.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use anvil_core::fs_util::atomic_write;
use anvil_core::user_config::anvil_dir;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// How often sessions look for a newer release.
pub const CHECK_INTERVAL_SECS: u64 = 24 * 60 * 60;

/// An update the background check installed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Installed {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateState {
    /// Unix seconds of the last check (started, not necessarily finished).
    #[serde(default)]
    pub last_check: u64,
    /// Newest release version seen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest: Option<String>,
    /// Installed in the background and not yet reported to a session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installed: Option<Installed>,
    /// Why the last check or install failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl UpdateState {
    fn path() -> Option<PathBuf> {
        anvil_dir().map(|dir| dir.join("update-state.json"))
    }

    /// The saved state; missing or unreadable means a fresh one.
    pub fn load() -> Self {
        Self::path()
            .and_then(|path| fs::read_to_string(path).ok())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::path().context("no home directory for the update state")?;
        let json = serde_json::to_string_pretty(self)?;
        atomic_write(&path, format!("{json}\n").as_bytes())
    }

    /// `true` when the last check is older than [`CHECK_INTERVAL_SECS`] (or in the future).
    pub fn check_due(&self, now: u64) -> bool {
        now < self.last_check || now - self.last_check >= CHECK_INTERVAL_SECS
    }
}

pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_check_is_due_once_a_day() {
        let state = UpdateState { last_check: 1_000_000, ..Default::default() };
        assert!(!state.check_due(1_000_000 + 60));
        assert!(state.check_due(1_000_000 + CHECK_INTERVAL_SECS));
        assert!(state.check_due(10), "a clock set back does not stop checks");
        assert!(UpdateState::default().check_due(now_secs()));
    }
}
