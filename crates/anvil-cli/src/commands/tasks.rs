//! `anvil tasks`: conflict-free team task ledger, JSON feature-list import/export, and verification.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use anvil_core::compressor::compress_output;
use anvil_core::config::AnvilConfig;
use anvil_core::proc_util::{TimedOutput, run_command_with_timeout};
use anvil_mcp::task_memory::record_closed_task;
use anvil_tasks::{
    ImportedFeatureList, ProgressUpdate, TaskStatus, TaskTarget, activate_task_from_meta,
    begin_existing_task, build_resume_brief, build_root_tasks_json, collect_task_files,
    consolidate_repo_tasks, export_feature_list, import_feature_list_in_group, list_task_groups,
    load_first_untracked_edit_at, migrate_legacy_task_ids, parse_feature_list_json,
    read_single_task, record_active_command_outcome, record_curated_task_in_group,
    record_task_progress, record_task_skip, resolve_author, resolve_merge, sanitize_group_name,
    start_task_in_group, task_progress_rel_path, validate_curated_task_title, verification,
    write_task_plan,
};
use anyhow::{Context, Result, bail};
use chrono::{DateTime, Utc};

use crate::cli::subcmds::TasksSubcmd;
use crate::commands::ExitCodeError;
use crate::ui;
use crate::ui::file_picker;
use crate::ui::prompt::{self, PromptOutcome, SelectOption};

mod import;
pub(crate) mod verify;

use import::*;
use verify::*;

/// Executes `anvil tasks <subcommand>`.
pub fn execute(root: &Path, sub: TasksSubcmd) -> Result<()> {
    match sub {
        TasksSubcmd::Start { request, group, id, verify, author } => {
            let target = TaskTarget {
                author: author.as_deref(),
                group: group.as_deref(),
                task_id: id.as_deref(),
            };
            cmd_start(root, &request, target, verify.as_deref())
        }
        TasksSubcmd::Record { title, summary, status, group, id, files, author } => cmd_record(
            root,
            &title,
            &summary,
            parse_status(&status)?,
            TaskTarget {
                author: author.as_deref(),
                group: group.as_deref(),
                task_id: id.as_deref(),
            },
            &files,
        ),
        TasksSubcmd::Skip { reason } => cmd_skip(root, &reason.join(" ")),
        TasksSubcmd::Update { .. } | TasksSubcmd::Done { .. } => execute_progress_cmd(root, sub),
        TasksSubcmd::Resume { task_id } => cmd_resume(root, task_id.as_deref()),
        TasksSubcmd::Plan { task_id, markdown_or_file, author } => {
            cmd_plan(root, &task_id, &markdown_or_file, author)
        }
        TasksSubcmd::Import { file, group, flat, tui, force, author } => {
            cmd_import(root, file, group.as_deref(), flat, tui, force, author.as_deref())
        }
        TasksSubcmd::Export { output, group, project } => {
            cmd_export(root, output.as_deref(), group.as_deref().or(project.as_deref()))
        }
        TasksSubcmd::Verify { task_id, record } => cmd_verify(root, &task_id, record),
        TasksSubcmd::MigrateIds => cmd_migrate_ids(root),
        TasksSubcmd::Build => {
            let consolidated = build_root_tasks_json(root)?;
            println!("built tasks.json: {} task(s)", consolidated.task_count);
            Ok(())
        }
        TasksSubcmd::List { group, status, limit } => {
            cmd_list(root, group.as_deref(), status.as_deref(), limit)
        }
        TasksSubcmd::MergeDriver { base, current, other } => {
            let consolidated = resolve_merge(&base, &current, &other, root)?;
            println!("merged tasks.json cleanly: {} task(s)", consolidated.task_count);
            Ok(())
        }
    }
}

fn execute_progress_cmd(root: &Path, sub: TasksSubcmd) -> Result<()> {
    match sub {
        TasksSubcmd::Update {
            task_id,
            summary,
            status,
            done,
            next,
            blocker,
            evidence,
            verify,
            files,
            author,
        } => cmd_append(
            root,
            &task_id,
            ProgressUpdate {
                status: parse_status(&status)?,
                summary: &summary,
                done_steps: &done,
                next_steps: &next,
                blocker: blocker.as_deref(),
                evidence: evidence.as_deref(),
                files: &files,
                verify: verify.as_deref(),
            },
            author.as_deref(),
        ),
        TasksSubcmd::Done { task_id, summary, evidence, files, author } => {
            anvil_tasks::review::ensure_reviewed(root, &task_id)?;
            cmd_append(
                root,
                &task_id,
                ProgressUpdate {
                    status: TaskStatus::Done,
                    summary: &summary,
                    evidence: evidence.as_deref(),
                    files: &files,
                    ..ProgressUpdate::default()
                },
                author.as_deref(),
            )
        }
        _ => Ok(()),
    }
}

fn cmd_start(
    root: &Path,
    request: &[String],
    target: TaskTarget<'_>,
    verify: Option<&str>,
) -> Result<()> {
    let resolved_author = match target.author {
        Some(a) => a.to_owned(),
        None => resolve_author(root)?,
    };
    if request.len() == 1
        && target.group.is_none()
        && target.task_id.is_none()
        && read_single_task(root, &request[0]).is_ok()
    {
        let (task, _) = begin_existing_task(root, &request[0], &resolved_author, None, verify)?;
        println!(
            "started existing task {} [{}] \"{}\" ({})",
            task.task_id,
            task.status,
            task.request,
            task_progress_rel_path(&task.task_id)
        );
        print_hint(verification::start_hint(&task.task_id, task.verify.as_deref()));
        return Ok(());
    }
    let clean_title = validate_curated_task_title(&request.join(" "))?;
    let meta =
        start_task_in_group(root, &resolved_author, &clean_title, target.group, target.task_id)?;
    let consolidated = build_root_tasks_json(root)?;
    activate_task_from_meta(root, &meta)?;
    println!(
        "started task {} by {} ({}, tasks.json total={})",
        meta.task_id,
        meta.created_by,
        task_progress_rel_path(&meta.task_id),
        consolidated.task_count
    );
    verification::record_start_details(root, &meta.task_id, &resolved_author, None, verify)?;
    print_hint(verification::start_hint(&meta.task_id, verify));
    Ok(())
}

fn print_hint(hint: Option<String>) {
    if let Some(hint) = hint {
        println!("verify-hint: {hint}");
    }
}

fn cmd_record(
    root: &Path,
    title: &str,
    summary: &str,
    status: TaskStatus,
    target: TaskTarget<'_>,
    files: &[String],
) -> Result<()> {
    // Recording the task forgets the edits it covers, and with them when the work began.
    let since = load_first_untracked_edit_at(root);
    let (meta, entry) = record_curated_task_in_group(root, title, summary, status, files, target)?;
    println!(
        "recorded task {} [{}] \"{}\" files={}",
        meta.task_id,
        entry.status,
        meta.request,
        entry.files_touched.len()
    );
    if entry.status == TaskStatus::Done {
        print_docs_steps(root, &entry.files_touched, since);
    }
    Ok(())
}

/// Prints the docs work finished work on `files` left, one step per line.
fn print_docs_steps(root: &Path, files: &[String], since: Option<DateTime<Utc>>) {
    let config = AnvilConfig::load_or_default(root).unwrap_or_default();
    for line in anvil_docs::followup::for_task(root, &config, files, since).instructions() {
        println!("{line}");
    }
}

fn cmd_migrate_ids(root: &Path) -> Result<()> {
    let migrated = migrate_legacy_task_ids(root)?;
    if migrated.is_empty() {
        println!("no legacy task IDs found in .harness/tasks/");
        return Ok(());
    }
    println!("{} migrated {} legacy task ID(s):", ui::green("✓"), migrated.len());
    for (old_id, new_id) in migrated {
        println!("  {} -> {}", ui::dim(&old_id), ui::cyan(&new_id));
    }
    Ok(())
}

fn cmd_skip(root: &Path, reason: &str) -> Result<()> {
    let state = record_task_skip(root, reason)?;
    println!("skipped task creation: {}", state.skip_reason.unwrap_or_default());
    Ok(())
}

fn cmd_append(
    root: &Path,
    task_id: &str,
    update: ProgressUpdate<'_>,
    author: Option<&str>,
) -> Result<()> {
    let resolved_author = match author {
        Some(a) => a.to_owned(),
        None => resolve_author(root)?,
    };
    let resolved_files = collect_task_files(root, Some(task_id), update.files);
    let scoped = ProgressUpdate { files: &resolved_files, ..update };
    let (task, entry) = record_task_progress(root, task_id, &resolved_author, scoped)?;
    println!(
        "updated {} [{}] entry={} files={} progress={}",
        task.task_id,
        entry.status,
        entry.entry_id,
        task.files_touched.len(),
        task_progress_rel_path(&task.task_id),
    );
    if entry.status == TaskStatus::Done {
        match record_closed_task(root, &resolved_author, &task, update.summary, update.evidence) {
            Ok(topic_key) => println!("memory: recorded {topic_key}"),
            Err(err) => eprintln!("memory: work record not saved: {err:#}"),
        }
        println!(
            "memory-hint: if this task settled a decision, a non-obvious root cause, or a constraint, save it with `anvil mem save` (or MCP `mem_save`) with --topic-key and --files."
        );
        print_hint(verification::close_hint(root, &task));
        print_docs_steps(root, &task.files_touched, Some(task.created_at));
    }
    Ok(())
}

fn cmd_resume(root: &Path, task_id: Option<&str>) -> Result<()> {
    let Some(brief) = build_resume_brief(root, task_id)? else {
        println!("no active or in_progress task to resume");
        return Ok(());
    };
    println!(
        "{} {} [{}] {}",
        ui::accent("resume:"),
        ui::cyan(&brief.task_id),
        brief.status,
        brief.title
    );
    ui::print_kv("progress_file", &brief.progress_file);
    ui::print_kv("summary", &brief.summary);
    if !brief.done_steps.is_empty() {
        ui::print_kv("done_steps", &brief.done_steps.join("; "));
    }
    if !brief.next_steps.is_empty() {
        ui::print_kv("next_steps", &brief.next_steps.join("; "));
    }
    if let Some(blk) = brief.blocker.as_deref() {
        ui::print_kv("blocker", blk);
    }
    if let Some(verify) = brief.verify.as_deref() {
        ui::print_kv("verify", verify);
    }
    if !brief.touched_files.is_empty() {
        ui::print_kv("touched_files", &brief.touched_files.join(", "));
    }
    if let Some(cmd) = brief.last_command.as_deref() {
        let tag = match brief.last_command_passed {
            Some(true) => "PASS",
            Some(false) => "FAIL",
            None => "UNKNOWN",
        };
        ui::print_kv("last_command", &format!("[{tag}] {cmd}"));
    }
    if !brief.dirty_files.is_empty() {
        ui::print_kv("dirty_files", &brief.dirty_files.join(", "));
    }
    Ok(())
}

fn cmd_plan(
    root: &Path,
    task_id: &str,
    markdown_or_file: &str,
    author: Option<String>,
) -> Result<()> {
    let resolved_author = match author {
        Some(a) => a,
        None => resolve_author(root)?,
    };
    let md = if Path::new(markdown_or_file).is_file() {
        fs::read_to_string(markdown_or_file)?
    } else {
        markdown_or_file.to_owned()
    };
    let path = write_task_plan(root, task_id, &resolved_author, &md)?;
    println!("wrote plan: {}", path.display());
    Ok(())
}

fn cmd_list(
    root: &Path,
    group_filter: Option<&str>,
    status_raw: Option<&str>,
    limit: usize,
) -> Result<()> {
    let filter = status_raw.map(parse_status).transpose()?;
    let g_norm = group_filter.map(str::trim).filter(|s| !s.is_empty());
    let consolidated = consolidate_repo_tasks(root)?;
    let items: Vec<_> = consolidated
        .tasks
        .into_iter()
        .filter(|t| filter.is_none_or(|s| t.status == s))
        .filter(|t| {
            g_norm.is_none_or(|g| {
                t.task_id.split_once('/').is_some_and(|(pfx, _)| pfx.eq_ignore_ascii_case(g))
                    || t.project.as_deref().is_some_and(|p| p.eq_ignore_ascii_case(g))
            })
        })
        .take(limit.max(1))
        .collect();
    if items.is_empty() {
        println!("no tasks recorded in .harness/tasks/");
        return Ok(());
    }
    for task in items {
        let verify_tag = if task.verify.is_some() { " [verify]" } else { "" };
        println!("{} [{}] {}{}", task.task_id, task.status, task.request, verify_tag);
    }
    Ok(())
}

fn parse_status(raw: &str) -> Result<TaskStatus> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "not_started" | "not-started" | "pending" | "todo" | "open" => Ok(TaskStatus::NotStarted),
        "in_progress" | "in-progress" | "progress" | "wip" => Ok(TaskStatus::InProgress),
        "blocked" => Ok(TaskStatus::Blocked),
        "done" | "completed" | "verified" => Ok(TaskStatus::Done),
        other => {
            bail!("invalid task status `{other}` (expected not_started|in_progress|blocked|done)")
        }
    }
}
