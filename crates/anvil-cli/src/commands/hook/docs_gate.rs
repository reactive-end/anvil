//! `Stop` gate: an agent finishes a large change only after it was asked to document it. The docs
//! steps `task_done` returns are easy to pass over, and work without a task never gets them.
//!
//! Each session keeps a window: since when its work has not been settled, and whether it committed
//! meanwhile. A `Stop` judges the files of that window and asks once per concept or module, so an
//! agent that decides against a document can finish, and the gate can never loop.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anvil_adapters::contract::{HookOutcome, NormalizedHookInput};
use anvil_core::config::AnvilConfig;
use anvil_core::fs_util::atomic_write;
use anvil_core::locale::Lang;
use anvil_docs::changes::{Documented, line_prints};
use anvil_docs::followup::{DocsFollowup, NewModule, for_turn};
use anvil_docs::git::committed_since;
use anvil_hooks::session_scope::session_file;
use anvil_tasks::{TaskStatus, load_active_task};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::error_log::log_hook_error;
use super::texts;

/// What a missing bundle is remembered as in [`Window::asked`].
const NO_BUNDLE: &str = "*";

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
struct Window {
    /// When the work no `Stop` has settled yet began.
    since: Option<DateTime<Utc>>,
    /// The session ran `git commit` since then, so part of the work left the working tree.
    #[serde(default)]
    committed: bool,
    /// Concepts and modules the agent was asked about, and when.
    #[serde(default)]
    asked: BTreeMap<String, DateTime<Utc>>,
    /// The session's files as they were when their concepts were last refreshed.
    #[serde(default)]
    documented: Documented,
}

impl Window {
    fn path(root: &Path, session: Option<&str>) -> PathBuf {
        session_file(root, session, "docs")
    }

    fn load(root: &Path, session: Option<&str>) -> Self {
        std::fs::read(Self::path(root, session))
            .ok()
            .and_then(|raw| serde_json::from_slice(&raw).ok())
            .unwrap_or_default()
    }

    /// `false` when the window could not be written.
    fn save(&self, root: &Path, session: Option<&str>) -> bool {
        let saved = serde_json::to_vec(self)
            .map_err(anyhow::Error::from)
            .and_then(|json| atomic_write(&Self::path(root, session), &json));
        if let Err(err) = &saved {
            log_hook_error(root, "docs-window", &format!("{err:#}"));
        }
        saved.is_ok()
    }

    /// The part of `pending` the agent was not asked about yet.
    fn unasked(&self, pending: &DocsFollowup) -> DocsFollowup {
        let new = |key: &str| !self.asked.contains_key(key);
        if pending.no_bundle && !new(NO_BUNDLE) {
            // Asked to start the docs and did not: the modules have nowhere to go.
            return DocsFollowup::default();
        }
        DocsFollowup {
            no_bundle: pending.no_bundle,
            refresh: pending.refresh.iter().filter(|key| new(key)).cloned().collect(),
            fill: pending.fill.iter().filter(|key| new(&hints_key(key))).cloned().collect(),
            settled: Vec::new(),
            create: pending.create.iter().filter(|module| new(&module.key())).cloned().collect(),
        }
    }

    /// Closes the window. What was asked in it and is still `pending` was declined, and is not
    /// asked again in this session; what got done can be asked again when its code changes later.
    fn settle(&mut self, root: &Path, pending: &DocsFollowup) {
        let declined = keys(pending);
        let since = self.since.take();
        self.committed = false;
        self.asked.retain(|key, at| since.is_some_and(|s| *at < s) || declined.contains(key));
        let settled = pending.settled.iter();
        self.documented.extend(settled.map(|file| (file.clone(), line_prints(root, file))));
    }
}

/// What a follow-up is remembered as.
fn keys(followup: &DocsFollowup) -> BTreeSet<String> {
    let modules = followup.create.iter().map(NewModule::key);
    let hints = followup.fill.iter().map(|key| hints_key(key));
    let bundle = followup.no_bundle.then(|| NO_BUNDLE.to_owned());
    followup.refresh.iter().cloned().chain(hints).chain(modules).chain(bundle).collect()
}

/// A concept just created with its hints is asked about again, as something else to do.
fn hints_key(key: &str) -> String {
    format!("{key}#hints")
}

/// Opens the session's window with its first prompt, or the first one after a settled `Stop`.
pub fn begin(root: &Path, session: Option<&str>) {
    if !root.join(".harness").is_dir() {
        return;
    }
    let mut window = Window::load(root, session);
    if window.since.is_none() {
        window.since = Some(Utc::now());
        window.save(root, session);
    }
}

/// Notes that the session committed: its work is no longer (only) in the working tree.
pub fn note_commit(root: &Path, session: Option<&str>) {
    let mut window = Window::load(root, session);
    if window.since.is_some() && !window.committed {
        window.committed = true;
        window.save(root, session);
    }
}

/// Holds `Stop` for the large changes of this window without an up-to-date concept, once each.
/// `changed` are the session's dirty files; `place` names the subrepo, when it is one.
pub fn stop_block(
    root: &Path,
    config: &AnvilConfig,
    input: &NormalizedHookInput,
    changed: &[String],
    lang: Lang,
    place: Option<&str>,
) -> Option<HookOutcome> {
    if !config.docs.require_on_stop {
        return None;
    }
    let session = input.session_id.as_deref();
    let mut window = Window::load(root, session);
    let since = window.since?;
    if is_unfinished(root, since) {
        return None;
    }
    let mut files = changed.to_vec();
    if window.committed {
        files.extend(committed_since(root, since));
        files.sort();
        files.dedup();
    }
    // A turn that only commits earlier work changes no file.
    files.retain(|rel| modified_since(&root.join(rel), since));
    let pending = for_turn(root, config, &files, since, &window.documented);
    let new = window.unasked(&pending);
    if new.is_empty() {
        window.settle(root, &pending);
        window.save(root, session);
        return None;
    }
    let now = Utc::now();
    window.asked.extend(keys(&new).into_iter().map(|key| (key, now)));
    // Without a record of the question the next `Stop` would ask it again, without end.
    window
        .save(root, session)
        .then(|| HookOutcome::block_stop(texts::docs_missing(lang, place, &new)))
}

/// The task stays open, or was parked in this window: its docs are due when it is done.
fn is_unfinished(root: &Path, since: DateTime<Utc>) -> bool {
    let Ok(Some(task)) = load_active_task(root) else {
        return false;
    };
    match task.status {
        _ if task.skipped => false,
        TaskStatus::InProgress => true,
        TaskStatus::Blocked => task.last_progress_at.is_some_and(|at| at >= since),
        TaskStatus::NotStarted | TaskStatus::Done => false,
    }
}

fn modified_since(path: &Path, since: DateTime<Utc>) -> bool {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .is_ok_and(|at| DateTime::<Utc>::from(at) >= since)
}
