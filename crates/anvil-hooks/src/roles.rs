//! Role enforcement for orchestrator mode: the orchestrator judges, executors write within scope.

use std::path::{Path, PathBuf};

use anvil_adapters::claude_code::agents::EXECUTOR_AGENT;
use anvil_adapters::contract::{HookOutcome, InboxMessage, MessageLevel, NormalizedHookInput};
use anvil_core::orchestrator_mode::{
    self, Announcement, grant_scope, granted_scope, overlapping_entry, path_key, recent_spawns,
    record_spawn, scope_allows,
};
use serde_json::Value;

use super::executors::{self, brief_scope, scope_of, subagents_dir};
use super::payload::{
    extract_command_field, extract_rel_file, extract_target_file_path, is_mutating_file_tool,
    is_within_root, resolve_hook_root, strip_tool_namespace,
};
use super::roles_shell;
use super::shell::targets::is_scratch_path;
use writes::{clean, written_paths};

mod cmdlets;
pub mod orchestrator_cmds;
pub mod writes;

/// Environment variable `anvil agy run` sets for the `agy` process: the run's scope paths joined by newlines.
pub const AGY_SCOPE_ENV: &str = "ANVIL_AGY_SCOPE";

const EXECUTOR_FORBIDDEN_TOOLS: &[&str] = &[
    "Agent",
    "Task",
    "Workflow",
    "task_start",
    "task_done",
    "task_skip",
    "task_record",
    "review_approve",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    /// The main thread: plans, delegates, and reviews.
    Orchestrator,
    /// `anvil-executor`: the only role that writes code.
    Executor,
    /// Any other subagent: read-only help for the orchestrator.
    Researcher,
}

/// Applies role rules to a tool call, or returns `None` when the mode is off or the call is fine.
pub fn check_roles(root: &Path, input: &NormalizedHookInput) -> Option<HookOutcome> {
    let home = enabled_root(root, input)?;
    match role_of(input) {
        Role::Executor => check_executor(&home, input),
        Role::Orchestrator => {
            check_delegation(&home, input).or_else(|| check_read_only(&home, input))
        }
        Role::Researcher => check_read_only(&home, input),
    }
}

/// The mode notice for a new prompt: the standing instructions while the mode is on, and one
/// explicit "off" notice after it is switched off, so earlier delegation instructions stop applying.
pub fn mode_reminder(root: &Path) -> Option<InboxMessage> {
    let announcement = orchestrator_mode::next_announcement(root).unwrap_or_else(|err| {
        super::error_log::log_hook_error(root, "orchestrator-mode", &format!("{err:#}"));
        orchestrator_mode::is_enabled(root).then_some(Announcement::On)
    })?;
    let text = match announcement {
        Announcement::On => format!(
            "ON. You are the orchestrator: understand, plan, decide, and review, but never write code. Delegate every edit to the `{EXECUTOR_AGENT}` agent with a self-contained brief that contains a `SCOPE: path, path` line (exact files or directories), the constraints, and the done command. Review each task with `review_packet` and `anvil check`, send corrections back to the executor, and approve with `review_approve` before `task_done`. Only the user can turn this mode off."
        ),
        Announcement::TurnedOff => format!(
            "OFF. The user switched orchestrator mode off: earlier orchestrator instructions (including `/orchestrate`) no longer apply. Do the work yourself in this thread and do not start `{EXECUTOR_AGENT}` agents; executors already running may finish."
        ),
    };
    Some(InboxMessage::new("orchestrator-mode", MessageLevel::Info, text, None))
}

/// While the mode is off, the main thread may not start `anvil-executor`: delegation is what the
/// mode turns on, and doing it anyway ignores the user's choice.
pub fn check_mode_off(root: &Path, input: &NormalizedHookInput) -> Option<HookOutcome> {
    if enabled_root(root, input).is_some() || role_of(input) != Role::Orchestrator {
        return None;
    }
    let tool = strip_tool_namespace(input.tool_name.as_deref())?;
    let kind = input.tool_input.as_ref()?.get("subagent_type")?.as_str()?;
    let starts_executor =
        matches!(tool, "Agent" | "Task") && kind.rsplit(':').next() == Some(EXECUTOR_AGENT);
    starts_executor.then(|| {
        HookOutcome::deny(format!(
            "Orchestrator mode is off, so `{EXECUTOR_AGENT}` is not used: do this work yourself in this thread. The user can turn delegation on with `anvil orchestrator on`."
        ))
    })
}

fn enabled_root(root: &Path, input: &NormalizedHookInput) -> Option<PathBuf> {
    let session_root = resolve_hook_root(root, input.cwd.as_deref());
    [session_root, root.to_path_buf()]
        .into_iter()
        .find(|candidate| orchestrator_mode::is_enabled(candidate))
}

fn role_of(input: &NormalizedHookInput) -> Role {
    if input.agent_id.is_none() {
        return Role::Orchestrator;
    }
    let kind = input.agent_type.as_deref().unwrap_or_default();
    if kind.rsplit(':').next() == Some(EXECUTOR_AGENT) { Role::Executor } else { Role::Researcher }
}

/// Requires a bounded scope on every brief and keeps the configured executor model and effort.
fn check_delegation(root: &Path, input: &NormalizedHookInput) -> Option<HookOutcome> {
    let tool = strip_tool_namespace(input.tool_name.as_deref())?;
    let args = input.tool_input.as_ref()?.as_object()?;
    let session = input.session_id.as_deref().unwrap_or("default");
    let text = |key: &str| args.get(key).and_then(Value::as_str).unwrap_or_default();
    let dir = subagents_dir(input.transcript_path.as_deref(), input.session_id.as_deref());
    if tool == "SendMessage" {
        let Ok(paths) = scope_of(root, text("message")) else {
            return None;
        };
        if let Some(clash) = dir
            .as_deref()
            .and_then(|d| find_clash(root, d, session, &paths, Some(text("to")), None))
        {
            return Some(clash);
        }
        let _ = grant_scope(root, session, &paths);
        return None;
    }
    let is_executor = text("subagent_type").rsplit(':').next() == Some(EXECUTOR_AGENT);
    if !matches!(tool, "Agent" | "Task") || !is_executor {
        return None;
    }
    let paths = match scope_of(root, text("prompt")) {
        Ok(paths) => paths,
        Err(err) => {
            return Some(HookOutcome::deny(format!(
                "Orchestrator mode: the executor brief has no usable scope ({err}). Add a line such as `SCOPE: src/auth.rs, tests/auth.rs` naming what it may edit."
            )));
        }
    };
    let call = input.tool_use_id.as_deref();
    if let Some(clash) =
        dir.as_deref().and_then(|d| find_clash(root, d, session, &paths, None, call))
    {
        return Some(clash);
    }
    let recorded = grant_scope(root, session, &paths)
        .and_then(|()| call.map_or(Ok(()), |id| record_spawn(root, session, id, &paths)));
    if let Err(err) = recorded {
        return Some(HookOutcome::deny(format!(
            "Orchestrator mode: could not record the executor scope ({err})."
        )));
    }
    if !args.contains_key("model") && !args.contains_key("effort") {
        return None;
    }
    let mut kept = args.clone();
    kept.remove("model");
    kept.remove("effort");
    Some(HookOutcome::overwrite(Value::Object(kept), None))
}

fn check_read_only(root: &Path, input: &NormalizedHookInput) -> Option<HookOutcome> {
    if is_mutating_file_tool(input.tool_name.as_deref()) {
        let target = extract_target_file_path(input.tool_input.as_ref(), root);
        if target.is_some_and(|abs| !is_within_root(root, &abs) && is_private_note(&abs)) {
            return None;
        }
        return Some(HookOutcome::deny(format!(
            "Orchestrator mode: only `{EXECUTOR_AGENT}` edits files. Delegate this change with the Agent tool and a `SCOPE:` line."
        )));
    }
    let (_, cmd) = extract_command_field(input.tool_input.as_ref())?;
    let reason = roles_shell::why_not_read_only(cmd)?;
    Some(HookOutcome::deny(format!(
        "Orchestrator mode: {reason}. This role only inspects and verifies; delegate the rest to `{EXECUTOR_AGENT}`."
    )))
}

/// Plans, memories, and scratch files outside the repository are the orchestrator's own notes.
fn is_private_note(path: &Path) -> bool {
    let norm = path.to_string_lossy().replace('\\', "/");
    norm.contains("/.claude/") || is_scratch_path(&norm)
}

/// The scope of the `anvil agy run` this process belongs to, from `ANVIL_AGY_SCOPE`.
pub fn agy_scope() -> Option<Vec<String>> {
    parse_agy_scope(&std::env::var(AGY_SCOPE_ENV).ok()?)
}

fn parse_agy_scope(raw: &str) -> Option<Vec<String>> {
    let paths: Vec<String> =
        raw.lines().map(str::trim).filter(|p| !p.is_empty()).map(str::to_owned).collect();
    (!paths.is_empty()).then_some(paths)
}

/// Executor rules for an Antigravity session started by `anvil agy run`: the run's `scope`
/// replaces the brief lookup, and the rules apply whether or not orchestrator mode is on.
pub fn check_agy_executor(
    root: &Path,
    input: &NormalizedHookInput,
    scope: &[String],
) -> Option<HookOutcome> {
    check_executor_scope(root, input, scope)
}

fn check_executor(root: &Path, input: &NormalizedHookInput) -> Option<HookOutcome> {
    check_executor_scope(root, input, &executor_scope(root, input))
}

fn check_executor_scope(
    root: &Path,
    input: &NormalizedHookInput,
    scope: &[String],
) -> Option<HookOutcome> {
    let tool = strip_tool_namespace(input.tool_name.as_deref())?;
    if EXECUTOR_FORBIDDEN_TOOLS.contains(&tool) {
        return Some(HookOutcome::deny(format!(
            "Orchestrator mode: `{tool}` belongs to the orchestrator. Finish your step and report back."
        )));
    }
    if is_mutating_file_tool(Some(tool)) {
        let abs = extract_target_file_path(input.tool_input.as_ref(), root)?;
        if !is_within_root(root, &abs) && is_scratch_path(&abs.to_string_lossy()) {
            return None;
        }
        if !is_within_root(root, &abs) {
            // A file in a linked git worktree is allowed by a scope entry naming it absolutely.
            let key = path_key(&abs);
            return (!scope_allows(scope, &key)).then(|| out_of_scope(&key, scope));
        }
        let rel = extract_rel_file(root, input.tool_input.as_ref()).unwrap_or_default();
        return (!scope_allows(scope, &rel)).then(|| out_of_scope(&rel, scope));
    }
    let (_, cmd) = extract_command_field(input.tool_input.as_ref())?;
    if let Some(reason) = roles_shell::why_not_executor(cmd) {
        return Some(HookOutcome::deny(format!("Orchestrator mode: {reason}.")));
    }
    let cwd = input.cwd.as_deref().map_or_else(|| root.to_path_buf(), PathBuf::from);
    written_paths(cmd).into_iter().find_map(|raw| {
        let abs = clean(&cwd.join(&raw));
        if !is_within_root(root, &abs) {
            let key = path_key(&abs);
            let allowed = is_scratch_path(&abs.to_string_lossy()) || scope_allows(scope, &key);
            return (!allowed).then(|| out_of_scope(&raw, scope));
        }
        let path_input = serde_json::json!({ "file_path": abs.to_string_lossy() });
        let rel = extract_rel_file(root, Some(&path_input)).unwrap_or_default();
        let is_build_output = rel
            .split('/')
            .any(|seg| matches!(seg, "target" | "dist" | "build" | "node_modules" | "coverage"));
        (!is_build_output && !scope_allows(scope, &rel)).then(|| out_of_scope(&rel, scope))
    })
}

/// The executor's own latest brief; the session's delegated paths when its transcript is unreadable.
fn executor_scope(root: &Path, input: &NormalizedHookInput) -> Vec<String> {
    let dir = subagents_dir(input.transcript_path.as_deref(), input.session_id.as_deref());
    dir.zip(input.agent_id.as_deref())
        .and_then(|(dir, agent)| brief_scope(&dir, agent, root))
        .unwrap_or_else(|| granted_scope(root, input.session_id.as_deref().unwrap_or("default")))
}

/// Refuses a brief whose scope may touch a file a running or just-started executor can edit.
/// `target` is the executor being briefed again, `call` the `Agent` call starting a new one.
fn find_clash(
    root: &Path,
    dir: &Path,
    session: &str,
    paths: &[String],
    target: Option<&str>,
    call: Option<&str>,
) -> Option<HookOutcome> {
    let known = executors::executors(dir);
    let running = known
        .iter()
        .filter(|e| {
            e.running && !target.is_some_and(|t| t == e.agent_id || e.name.as_deref() == Some(t))
        })
        .filter_map(|e| {
            Some((format!("executor `{}`", e.agent_id), brief_scope(dir, &e.agent_id, root)?))
        });
    let starting = recent_spawns(root, session).into_iter().filter(|(id, _)| {
        Some(id.as_str()) != call && !known.iter().any(|e| e.tool_use_id.as_deref() == Some(id))
    });
    let starting =
        starting.map(|(id, scope)| (format!("the executor being started by `{id}`"), scope));
    running.chain(starting).find_map(|(who, scope)| {
        let (mine, theirs) = overlapping_entry(paths, &scope)?;
        Some(HookOutcome::deny(format!(
            "Orchestrator mode: `{mine}` in this brief overlaps `{theirs}`, which {who} may still edit. Executors that run at the same time must not share files: give the shared file to one of them, or wait for it to finish."
        )))
    })
}

fn out_of_scope(rel: &str, scope: &[String]) -> HookOutcome {
    let allowed = if scope.is_empty() { "nothing".to_owned() } else { scope.join(", ") };
    HookOutcome::deny(format!(
        "Orchestrator mode: `{rel}` is outside the delegated scope ({allowed}). Do not work around this; report to the orchestrator what you need and why."
    ))
}

#[cfg(test)]
mod tests;
