//! Per-turn, per-agent record of what each agent already looked up in the graph and docs.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use anvil_adapters::contract::NormalizedHookInput;
use anvil_core::fs_util::{atomic_write, with_file_lock};
use serde::{Deserialize, Serialize};

use super::log_hook_error;

const STATE_FILE: &str = ".harness/.state/search-cascade.json";
const LOCK_FILE: &str = ".harness/.state/search-cascade.lock";
/// Per-turn state on the hook's hot path: rather than stall the tool call, a write that cannot
/// get the lock in time is skipped (the next search is checked again).
const LOCK_TIMEOUT_MS: u64 = 500;
/// Terms kept per agent and turn; later ones are dropped (the search is then checked again).
const MAX_TERMS: usize = 400;
/// A consulted term this long or longer also covers the search words that contain it (and the
/// other way round): looking up `format` covers a search for `formatDate`.
const MIN_PARTIAL_LEN: usize = 4;

/// What one agent looked up this turn.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct Lookups {
    /// Lowercase terms of its graph and docs lookups, and of the searches already answered.
    #[serde(default)]
    terms: BTreeSet<String>,
    /// It made a lookup without terms (a whole-repository outline, a concept read): every search
    /// counts as covered.
    #[serde(default)]
    any: bool,
}

impl Lookups {
    fn covers(&self, words: &[String]) -> bool {
        self.any || (!words.is_empty() && words.iter().all(|word| self.covers_word(word)))
    }

    fn covers_word(&self, word: &str) -> bool {
        self.terms.iter().any(|term| {
            term == word
                || (term.chars().count() >= MIN_PARTIAL_LEN && word.contains(term.as_str()))
                || (word.chars().count() >= MIN_PARTIAL_LEN && term.contains(word))
        })
    }
}

/// Lookups per `session:agent` key.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Consulted {
    #[serde(default)]
    agents: BTreeMap<String, Lookups>,
}

/// `<session>:<agent_id>` for a subagent, `<session>:main` for the main thread.
fn agent_key(input: &NormalizedHookInput) -> String {
    let session = input.session_id.as_deref().unwrap_or_default();
    let agent = input.agent_id.as_deref().filter(|id| !id.is_empty()).unwrap_or("main");
    format!("{session}:{agent}")
}

fn load(root: &Path) -> Consulted {
    fs::read_to_string(root.join(STATE_FILE))
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

/// Whether the agent behind `input` already looked up every word of a search this turn.
pub fn covers(root: &Path, input: &NormalizedHookInput, words: &[String]) -> bool {
    load(root).agents.get(&agent_key(input)).is_some_and(|lookups| lookups.covers(words))
}

/// Records that the agent behind `input` looked up `terms` (an empty list covers every search).
pub fn record(root: &Path, input: &NormalizedHookInput, terms: &[String]) {
    let key = agent_key(input);
    if load(root).agents.get(&key).is_some_and(|lookups| {
        if terms.is_empty() { lookups.any } else { terms.iter().all(|t| lookups.terms.contains(t)) }
    }) {
        return;
    }
    let result = with_file_lock(&root.join(LOCK_FILE), LOCK_TIMEOUT_MS, || {
        let mut state = load(root);
        let lookups = state.agents.entry(key.clone()).or_default();
        if terms.is_empty() {
            lookups.any = true;
        }
        for term in terms {
            if lookups.terms.len() >= MAX_TERMS {
                break;
            }
            lookups.terms.insert(term.clone());
        }
        atomic_write(&root.join(STATE_FILE), serde_json::to_string(&state)?.as_bytes())
    });
    if let Err(err) = result {
        log_hook_error(root, "pre-tool-use:search-state", &err);
    }
}

/// Forgets every lookup; called when a new user prompt starts a turn.
pub fn clear_turn(root: &Path) {
    let _ = fs::remove_file(root.join(STATE_FILE));
}
