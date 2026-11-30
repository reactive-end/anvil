//! Local safe-mode switch. On (the default) the security guard asks before risky commands; off, Anvil
//! works without asking: risky categories run, while denied ones and changes to the guard still
//! need the user.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::fs_util::{atomic_write, with_file_lock};

/// Where the switch lives, relative to the repository root; the guard protects it from the agent.
pub const STATE_FILE: &str = ".harness/.state/safe-mode.json";

const LOCK_TIMEOUT_MS: u64 = crate::fs_util::STATE_LOCK_TIMEOUT_MS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct SafeState {
    enabled: bool,
    /// The agent was last told safe mode is off, so locking it again needs one explicit notice:
    /// otherwise the "work without asking" instruction stays in its context.
    announced_off: bool,
}

impl Default for SafeState {
    fn default() -> Self {
        Self { enabled: true, announced_off: false }
    }
}

/// What the next prompt should tell the agent about safe mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Announcement {
    /// Safe mode is off: repeat that the agent works without asking.
    Off,
    /// Safe mode was switched back on since the agent was last told it was off: say so once.
    TurnedOn,
}

/// Returns `true` unless the user switched safe mode off for this working copy. A missing or
/// unreadable state file reads as on.
pub fn is_enabled(root: &Path) -> bool {
    read_state(root).enabled
}

/// Switches safe mode on or off.
pub fn set_enabled(root: &Path, enabled: bool) -> Result<()> {
    update_state(root, |state| state.enabled = enabled)
}

/// Decides the safe-mode announcement for a new prompt and records it, so `TurnedOn` is given once.
/// `None` when safe mode is on and the agent already knows.
pub fn next_announcement(root: &Path) -> Result<Option<Announcement>> {
    let state = read_state(root);
    let announcement = match (state.enabled, state.announced_off) {
        (false, _) => Some(Announcement::Off),
        (true, true) => Some(Announcement::TurnedOn),
        (true, false) => None,
    };
    if state.announced_off == state.enabled {
        update_state(root, |state| state.announced_off = !state.enabled)?;
    }
    Ok(announcement)
}

fn state_path(root: &Path) -> PathBuf {
    root.join(STATE_FILE)
}

fn read_state(root: &Path) -> SafeState {
    fs::read(state_path(root))
        .ok()
        .and_then(|raw| serde_json::from_slice(&raw).ok())
        .unwrap_or_default()
}

fn update_state(root: &Path, change: impl FnOnce(&mut SafeState)) -> Result<()> {
    let path = state_path(root);
    with_file_lock(&path.with_extension("json.lock"), LOCK_TIMEOUT_MS, || {
        let mut state = read_state(root);
        change(&mut state);
        let json = serde_json::to_vec_pretty(&state).context("failed to serialize safe mode")?;
        atomic_write(&path, &json)
    })
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    #[test]
    fn safe_mode_is_on_until_the_user_switches_it_off() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        assert!(is_enabled(root));
        set_enabled(root, false).unwrap();
        assert!(!is_enabled(root));
        set_enabled(root, true).unwrap();
        assert!(is_enabled(root));
    }

    #[test]
    fn an_unreadable_state_file_reads_as_on() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join(".harness/.state")).unwrap();
        fs::write(root.join(STATE_FILE), "{not json").unwrap();
        assert!(is_enabled(root));
    }

    #[test]
    fn off_is_repeated_and_locking_again_is_announced_once() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        assert_eq!(next_announcement(root).unwrap(), None);
        set_enabled(root, false).unwrap();
        assert_eq!(next_announcement(root).unwrap(), Some(Announcement::Off));
        assert_eq!(next_announcement(root).unwrap(), Some(Announcement::Off));
        set_enabled(root, true).unwrap();
        assert_eq!(next_announcement(root).unwrap(), Some(Announcement::TurnedOn));
        assert_eq!(next_announcement(root).unwrap(), None);
    }
}
