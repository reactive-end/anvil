//! The work record a closed task leaves in memory: what was done, where, and how it was verified.
//! It is a `session` note keyed `session:task:<id>`, linked to the files the task touched, so the
//! next sessions see it at start and when they open those files, without anyone asking.

use std::path::Path;

use anvil_memory::{MemoryEngine, MemoryKind, ObservationInput};
use anvil_tasks::{ConsolidatedTask, task_progress_rel_path};
use anyhow::Result;

/// Files named in the record; all of them stay linked and listed in the progress file.
const MAX_FILES: usize = 8;
const MAX_TITLE_CHARS: usize = 120;
/// Told to the agent every time a task closes: the work record is automatic, lessons are not.
pub const SAVE_LESSONS_HINT: &str = "If this task settled a decision, a non-obvious root cause, or a constraint, save it with `mem_save` (kind decision, gotcha, or domain; a topic_key; related_files).";

/// Saves or refreshes the work record of `task`, closed with `summary`; returns its topic key.
pub fn record_closed_task(
    root: &Path,
    author: &str,
    task: &ConsolidatedTask,
    summary: &str,
    evidence: Option<&str>,
) -> Result<String> {
    let topic_key = format!("session:task:{}", task.task_id);
    let title: String =
        format!("{} done: {}", task.task_id, task.request).chars().take(MAX_TITLE_CHARS).collect();
    let progress = task_progress_rel_path(&task.task_id);
    let shown: Vec<&str> = task.files_touched.iter().take(MAX_FILES).map(String::as_str).collect();
    let location = if shown.is_empty() { progress.clone() } else { shown.join(", ") };
    let learned = match evidence.map(str::trim).filter(|e| !e.is_empty()) {
        Some(proof) => format!("Verified with: {proof}. History: {progress}"),
        None => format!("History: {progress}"),
    };
    let mut input = ObservationInput::new(
        MemoryKind::Session,
        title,
        summary.trim(),
        "Work record saved when the task closed.",
        location,
        learned,
    );
    input.topic_key = Some(topic_key.clone());
    input.related_files.clone_from(&task.files_touched);
    MemoryEngine::open_without_sync(root, author)?.save(input)?;
    Ok(topic_key)
}
