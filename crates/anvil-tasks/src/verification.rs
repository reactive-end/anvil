//! How a task is checked: the `verify` command it carries, and what to say when it starts without
//! one or closes without having run it.

use std::path::Path;

use anyhow::Result;

use crate::model::{ConsolidatedTask, TaskStatus};
use crate::progress::{ProgressUpdate, record_task_progress};

const EVIDENCE_PREFIX: &str = "verify (exit=";

/// The evidence `anvil tasks verify --record` writes.
pub fn run_evidence(exit_code: i32, summary: &str) -> String {
    format!("{EVIDENCE_PREFIX}{exit_code}): {summary}")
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

/// Says how a closed task was left unchecked: a verify command that never passed, or neither a
/// command nor evidence.
pub fn close_hint(task: &ConsolidatedTask) -> Option<String> {
    let passed = format!("{EVIDENCE_PREFIX}0)");
    let ran =
        task.entries.iter().filter_map(|e| e.evidence.as_deref()).any(|e| e.starts_with(&passed));
    let id = &task.task_id;
    match (&task.verify, &task.evidence) {
        (Some(command), _) if !ran => Some(format!(
            "{id} closed without its verify command: run `anvil tasks verify {id} --record` (`{command}`)."
        )),
        (None, None) => Some(format!(
            "{id} closed with neither a verify command nor evidence: say what checked it with \
             `anvil tasks update {id} \"...\" --status done --evidence \"...\"`."
        )),
        _ => None,
    }
}
