//! Brief replies (`anvil brief`): a setting of the person, kept in `~/.anvil/config.json`, that
//! shapes the agent's replies to them in every project. Which sessions already have the rules is
//! tracked per repository, so each session gets them in full once and later prompts one line.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::fs_util::{atomic_write, with_file_lock};
use crate::user_config::UserConfig;

/// Sessions given the rules, relative to the repository root.
pub const STATE_FILE: &str = ".harness/.state/brief-mode.json";

/// Most sessions remembered; the oldest is forgotten first and only gets the rules again.
const MAX_SESSIONS: usize = 16;

const LOCK_TIMEOUT_MS: u64 = crate::fs_util::STATE_LOCK_TIMEOUT_MS;

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct BriefState {
    /// Sessions whose context holds the rules, oldest first (`""` for an agent without session ids).
    told: Vec<String>,
}

/// What the agent should hear about brief replies at a session start or a new prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Announcement {
    /// On, and this context lacks the rules: give them in full.
    Rules,
    /// On, and this session already has the rules: a one-line reminder.
    Reminder,
    /// Off since this session was given the rules: say once that they no longer apply.
    TurnedOff,
}

/// Whether the person turned brief replies on; a missing config file reads as off.
pub fn is_enabled() -> Result<bool> {
    Ok(UserConfig::load()?.replies.brief)
}

/// Switches brief replies on or off for every project of this user.
pub fn set_enabled(enabled: bool) -> Result<()> {
    let mut config = UserConfig::load()?;
    config.replies.brief = enabled;
    config.save()
}

/// Decides what `session` should hear and records it, so the rules are given once per session.
/// `fresh_context` is a session start (new, resumed, cleared or compacted), whose context may no
/// longer hold the rules: while on, they are given again.
pub fn announce(
    root: &Path,
    session: Option<&str>,
    enabled: bool,
    fresh_context: bool,
) -> Result<Option<Announcement>> {
    let key = session.unwrap_or_default();
    let told = read_state(root).told.iter().any(|known| known == key);
    let announcement = match (enabled, told) {
        (true, true) if !fresh_context => Some(Announcement::Reminder),
        (true, _) => Some(Announcement::Rules),
        (false, true) => Some(Announcement::TurnedOff),
        (false, false) => None,
    };
    if told != enabled {
        update_state(root, |state| {
            state.told.retain(|known| known != key);
            if enabled {
                state.told.push(key.to_owned());
                let excess = state.told.len().saturating_sub(MAX_SESSIONS);
                state.told.drain(..excess);
            }
        })?;
    }
    Ok(announcement)
}

fn state_path(root: &Path) -> PathBuf {
    root.join(STATE_FILE)
}

fn read_state(root: &Path) -> BriefState {
    fs::read(state_path(root))
        .ok()
        .and_then(|raw| serde_json::from_slice(&raw).ok())
        .unwrap_or_default()
}

fn update_state(root: &Path, change: impl FnOnce(&mut BriefState)) -> Result<()> {
    let path = state_path(root);
    with_file_lock(&path.with_extension("json.lock"), LOCK_TIMEOUT_MS, || {
        let mut state = read_state(root);
        change(&mut state);
        let json = serde_json::to_vec_pretty(&state).context("failed to serialize brief mode")?;
        atomic_write(&path, &json)
    })
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    fn prompt(root: &Path, session: &str, enabled: bool) -> Option<Announcement> {
        announce(root, Some(session), enabled, false).unwrap()
    }

    #[test]
    fn a_session_gets_the_rules_once_then_reminders_and_one_notice_when_switched_off() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        assert_eq!(prompt(root, "a", false), None);
        assert_eq!(prompt(root, "a", true), Some(Announcement::Rules));
        assert_eq!(prompt(root, "a", true), Some(Announcement::Reminder));
        assert_eq!(prompt(root, "a", false), Some(Announcement::TurnedOff));
        assert_eq!(prompt(root, "a", false), None);
        assert_eq!(prompt(root, "a", true), Some(Announcement::Rules));
    }

    #[test]
    fn each_session_and_each_fresh_context_gets_the_rules() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        assert_eq!(prompt(root, "a", true), Some(Announcement::Rules));
        assert_eq!(prompt(root, "b", true), Some(Announcement::Rules));
        assert_eq!(prompt(root, "a", true), Some(Announcement::Reminder));
        let compacted = announce(root, Some("a"), true, true).unwrap();
        assert_eq!(compacted, Some(Announcement::Rules));
        assert_eq!(announce(root, None, true, false).unwrap(), Some(Announcement::Rules));
        assert_eq!(announce(root, None, true, false).unwrap(), Some(Announcement::Reminder));
    }

    #[test]
    fn only_the_newest_sessions_are_remembered() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        for n in 0..=MAX_SESSIONS {
            assert_eq!(prompt(root, &n.to_string(), true), Some(Announcement::Rules));
        }
        assert_eq!(read_state(root).told.len(), MAX_SESSIONS);
        assert_eq!(prompt(root, "0", false), None, "the oldest session was forgotten");
        assert_eq!(prompt(root, "1", false), Some(Announcement::TurnedOff));
    }
}
