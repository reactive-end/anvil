//! Memory the agent gets without asking for it: the digest that opens a session and, when the agent
//! reads or edits a file, the records linked to that file, each record once per session.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use anvil_adapters::contract::{InboxMessage, MessageLevel, NormalizedHookInput};
use anvil_core::fs_util::atomic_write;
use anvil_memory::MemoryEngine;
use anvil_memory::model::SearchHit;
use serde::{Deserialize, Serialize};

use super::error_log::log_hook_error;

const SOURCE: &str = "anvil-memory";
const DB_FILE: &str = ".harness/.state/anvil.db";
const STATE_FILE: &str = ".harness/.state/memory-recalled.json";
/// Records shown for one file.
const PER_FILE: usize = 3;
/// Records fetched for one file before the ones already shown this session are left out.
const CANDIDATES: usize = 12;
const OPEN_HINT: &str = "open one with `mem_get <key>` before relying on it";

/// The linked records already shown in `session`, per agent: a subagent starts with a context of
/// its own, so what the main thread was shown does not count for it.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Recalled {
    session: String,
    #[serde(default)]
    agents: BTreeMap<String, BTreeSet<String>>,
}

/// `[gotcha] Title (key)`: the kind, the title, and the key `mem_get` opens the record with.
fn label(hit: &SearchHit) -> String {
    let key = if hit.topic_key.is_empty() { &hit.id } else { &hit.topic_key };
    let scope = if hit.scope.is_repo() { "" } else { " global" };
    format!("[{}{scope}] {} ({key})", hit.kind, hit.title)
}

/// The session-start line: each record's label, then how to read one.
pub fn digest(hits: &[SearchHit]) -> String {
    let labels: Vec<String> = hits.iter().map(label).collect();
    format!("{} — {OPEN_HINT}", labels.join("; "))
}

/// Forgets which linked records were shown, so a new, resumed, or compacted session sees them again.
pub fn reset(root: &Path) {
    if let Err(err) = fs::remove_file(root.join(STATE_FILE))
        && err.kind() != ErrorKind::NotFound
    {
        log_hook_error(root, "session-start:memory-recall", &err);
    }
}

/// The records linked to `rel` that this session has not been shown yet, as one message.
pub fn on_file_opened(root: &Path, input: &NormalizedHookInput, rel: &str) -> Option<InboxMessage> {
    if !root.join(DB_FILE).is_file() {
        return None;
    }
    let hits = match MemoryEngine::open_without_sync(root, "hook")
        .and_then(|engine| engine.linked_to_file(rel, CANDIDATES))
    {
        Ok(hits) => hits,
        Err(err) => {
            log_hook_error(root, "post-tool-use:memory-recall", &err);
            return None;
        }
    };
    let session = input.session_id.clone().unwrap_or_default();
    let agent = input.agent_id.clone().unwrap_or_default();
    // A missing or unreadable state file only means nothing was shown yet.
    let mut recalled = load(root)
        .filter(|r| r.session == session)
        .unwrap_or_else(|| Recalled { session, agents: BTreeMap::new() });
    let shown = recalled.agents.entry(agent).or_default();
    let fresh: Vec<&SearchHit> =
        hits.iter().filter(|h| !shown.contains(&h.id)).take(PER_FILE).collect();
    if fresh.is_empty() {
        return None;
    }
    shown.extend(fresh.iter().map(|h| h.id.clone()));
    save(root, &recalled);
    let labels: Vec<String> = fresh.into_iter().map(label).collect();
    let text = format!("Memory linked to {rel}: {} — {OPEN_HINT}", labels.join("; "));
    Some(InboxMessage::new(SOURCE, MessageLevel::Info, text, None))
}

fn load(root: &Path) -> Option<Recalled> {
    let raw = fs::read_to_string(root.join(STATE_FILE)).ok()?;
    serde_json::from_str(&raw).ok()
}

fn save(root: &Path, recalled: &Recalled) {
    let written = serde_json::to_vec(recalled)
        .map_err(anyhow::Error::from)
        .and_then(|bytes| atomic_write(&root.join(STATE_FILE), &bytes));
    if let Err(err) = written {
        log_hook_error(root, "post-tool-use:memory-recall", &err);
    }
}
