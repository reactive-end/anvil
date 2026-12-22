//! How a task is checked: the `verify` command it carries, which content each recorded run saw,
//! and what to say when a task starts without a command or closes without a pass that still holds.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anvil_core::fs_util::atomic_write;
use anvil_core::stats::scope_key;
use anyhow::{Context, Result, bail};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::builder::read_single_task;
use crate::files::review_files;
use crate::model::{ConsolidatedTask, TaskStatus};
use crate::progress::{ProgressUpdate, record_task_progress};

const EVIDENCE_PREFIX: &str = "verify (exit=";
/// Runs of tasks beyond this many are forgotten, oldest first.
const MAX_RUNS: usize = 100;
const NAMED_FILES: usize = 3;
const PROSE: &[&str] = &["md", "mdx", "rst", "adoc", "txt"];

/// The last recorded run of a task's verify command and the content it judged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct VerifyRun {
    command: String,
    passed: bool,
    /// Content hash of each file of the task when the command ran.
    files: BTreeMap<String, String>,
    at: DateTime<Utc>,
}

/// What the recorded runs prove about a task as it is now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckState {
    /// The task carries no verify command.
    NoCommand,
    /// The command never passed, or its last run failed.
    NotPassed,
    /// It passed, but not for this: the files or the command changed afterwards.
    Outdated(String),
    /// The last run passed on the current content.
    Holds,
}

/// The evidence `anvil tasks verify --record` writes.
pub fn run_evidence(exit_code: i32, summary: &str) -> String {
    format!("{EVIDENCE_PREFIX}{exit_code}): {summary}")
}

/// Remembers a run of `command` for `task_id` with the content of the task's files right now.
pub fn record_run(repo: &Path, task_id: &str, command: &str, passed: bool) -> Result<()> {
    let mut runs = load_runs(repo);
    let run = VerifyRun {
        command: command.to_owned(),
        passed,
        files: hashes(repo, checked_files(repo, task_id)),
        at: Utc::now(),
    };
    runs.insert(task_id.to_owned(), run);
    while runs.len() > MAX_RUNS {
        let oldest = runs.iter().min_by_key(|(_, run)| run.at).map(|(id, _)| id.clone());
        oldest.and_then(|id| runs.remove(&id));
    }
    let path = runs_path(repo);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).with_context(|| format!("failed to create {}", dir.display()))?;
    }
    atomic_write(&path, serde_json::to_string_pretty(&runs)?.as_bytes())
}

/// Judges the recorded runs of `task` against its files and its command now.
pub fn check_state(repo: &Path, task: &ConsolidatedTask) -> CheckState {
    let Some(command) = task.verify.as_deref() else {
        return CheckState::NoCommand;
    };
    let Some(run) = load_runs(repo).remove(&task.task_id) else {
        // The runs are local to a clone; the ledger may hold a pass another clone recorded.
        let passed = format!("{EVIDENCE_PREFIX}0)");
        let mut evidence = task.entries.iter().filter_map(|entry| entry.evidence.as_deref());
        let ran = evidence.any(|text| text.starts_with(&passed));
        return if ran { CheckState::Holds } else { CheckState::NotPassed };
    };
    if !run.passed {
        return CheckState::NotPassed;
    }
    if run.command != command {
        return CheckState::Outdated(format!("the command was `{}` when it passed", run.command));
    }
    // A file the run saw and the task no longer lists (reverted since) still counts.
    let mut files = checked_files(repo, &task.task_id);
    files.extend(run.files.keys().cloned());
    match changed_since(&run.files, &hashes(repo, files)) {
        Some(files) => CheckState::Outdated(format!("{files} changed after it passed")),
        None => CheckState::Holds,
    }
}

/// Refuses to close a task whose verify command does not hold for its current content, unless the
/// caller says in `evidence` what else checked it.
///
/// Returns the evidence to record: the caller's own words, marked when they stand in for the
/// command, so the ledger never shows an outdated pass as a current one.
pub fn closing_evidence(
    repo: &Path,
    task_id: &str,
    command: Option<&str>,
    evidence: Option<&str>,
) -> Result<Option<String>> {
    let mut task = read_single_task(repo, task_id)?;
    if let Some(command) = command {
        task.verify = Some(command.to_owned());
    }
    let why = match check_state(repo, &task) {
        CheckState::NoCommand | CheckState::Holds => return Ok(evidence.map(str::to_owned)),
        CheckState::NotPassed => "its verify command has not passed".to_owned(),
        CheckState::Outdated(why) => format!("its last pass is outdated: {why}"),
    };
    match evidence.map(str::trim).filter(|text| !text.is_empty()) {
        Some(text) => Ok(Some(format!("{text} [{why}]"))),
        None => bail!(
            "{task_id} is not closed: {why}. Run `anvil tasks verify {task_id} --record` \
             (`{}`), which closes it when it passes, or say in `evidence` what else checked the \
             current code",
            task.verify.as_deref().unwrap_or_default()
        ),
    }
}

/// Records the plan note and the verify command a new task is started with, when it has either.
pub fn record_start_details(
    repo: &Path,
    task_id: &str,
    author: &str,
    summary: Option<&str>,
    verify: Option<&str>,
) -> Result<()> {
    if summary.is_none() && verify.is_none() {
        return Ok(());
    }
    let update = ProgressUpdate {
        status: TaskStatus::InProgress,
        summary: summary.unwrap_or("Set the verify command"),
        verify,
        ..ProgressUpdate::default()
    };
    record_task_progress(repo, task_id, author, update).map(|_| ())
}

/// Asks for a verify command when the task has none.
pub fn start_hint(task_id: &str, verify: Option<&str>) -> Option<String> {
    verify.is_none().then(|| {
        format!(
            "{task_id} has no verify command. Set the one that checks it (`cargo test -p x`) with \
             `task_update` `verify` or `anvil tasks update {task_id} \"...\" --verify \"...\"`."
        )
    })
}

/// Says how a closed task was left unchecked: a verify command whose pass does not hold for the
/// current code, or neither a command nor evidence.
pub fn close_hint(repo: &Path, task: &ConsolidatedTask) -> Option<String> {
    let id = &task.task_id;
    let command = task.verify.as_deref().unwrap_or_default();
    match check_state(repo, task) {
        CheckState::Holds => None,
        CheckState::NotPassed => Some(format!(
            "{id} closed without its verify command: run `anvil tasks verify {id} --record` (`{command}`)."
        )),
        CheckState::Outdated(why) => Some(format!(
            "{id} closed on an outdated check ({why}): run `anvil tasks verify {id} --record` (`{command}`)."
        )),
        CheckState::NoCommand if task.evidence.is_none() => Some(format!(
            "{id} closed with neither a verify command nor evidence: say what checked it with \
             `anvil tasks update {id} \"...\" --status done --evidence \"...\"`."
        )),
        CheckState::NoCommand => None,
    }
}

/// The files of the task a check could depend on; prose is left out, so writing the documentation
/// last does not ask for another test run.
fn checked_files(repo: &Path, task_id: &str) -> Vec<String> {
    let mut files = review_files(repo, task_id);
    files.retain(|file| {
        let extension = file.rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase());
        !extension.is_some_and(|ext| PROSE.contains(&ext.as_str()))
    });
    files
}

/// The current content hash of each file.
fn hashes(repo: &Path, files: Vec<String>) -> BTreeMap<String, String> {
    files
        .into_iter()
        .map(|file| {
            let hash = scope_key(repo, std::slice::from_ref(&file));
            (file, hash)
        })
        .collect()
}

/// Names the files that differ between two sets of hashes, `None` when they are the same.
fn changed_since(
    then: &BTreeMap<String, String>,
    now: &BTreeMap<String, String>,
) -> Option<String> {
    let mut changed: Vec<&str> = now
        .iter()
        .filter(|(file, hash)| then.get(*file) != Some(*hash))
        .map(|(file, _)| file.as_str())
        .collect();
    let extra = changed.len().saturating_sub(NAMED_FILES);
    changed.truncate(NAMED_FILES);
    let more = if extra > 0 { format!(" and {extra} more") } else { String::new() };
    (!changed.is_empty()).then(|| format!("{}{more}", changed.join(", ")))
}

fn runs_path(repo: &Path) -> PathBuf {
    repo.join(".harness").join(".state").join("verify_runs.json")
}

/// The recorded runs. An unreadable file counts as no runs, which asks for the check again.
fn load_runs(repo: &Path) -> BTreeMap<String, VerifyRun> {
    fs::read_to_string(runs_path(repo))
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}
