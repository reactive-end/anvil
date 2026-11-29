//! `anvil hook`: unified Antigravity & Claude Code hook dispatcher.

mod backend_db;
mod docs_watch;
mod gates;
pub mod git_install;
mod search_guard;
mod task_auto;
mod texts;
mod token_guard;
mod token_guard_shell;

pub(crate) use anvil_hooks::error_log;
pub use anvil_hooks::security_guard;
use anvil_hooks::{
    executors, payload, roles, roles_shell, session_scope, shell, token_guard_media,
};

use anyhow::Result;
use std::io::{self, Read};
use std::path::Path;
use std::time::Instant;

use anvil_adapters::contract::{
    AdapterKind, HookEvent, HookOutcome, InboxMessage, MessageLevel, NormalizedHookInput,
    PermissionAction,
};
use anvil_adapters::sync::discover_umbrella_subrepos;
use anvil_adapters::{antigravity, claude_code};
use anvil_core::circuit_breaker::CircuitBreaker;
use anvil_core::config::{AnvilConfig, MobileQaDriver, WebQaDriver};
use anvil_core::diff_classifier::{ChangedFile, classify_files};
use anvil_core::fs_util::with_file_lock;
use anvil_core::git::{self, DiffScope};
use anvil_core::locale::Lang;
use anvil_core::orchestrator_mode;
use anvil_core::stats::{StatsEvent, record_event};
use anvil_graph::CodeGraphEngine;
use anvil_graph::builder::update_file;
use anvil_graph::store;
use anvil_memory::MemoryEngine;
use anvil_tasks::resolve_author_fast;
use serde_json::Value;

use crate::commands::prompt::assist;
use crate::daemon::protocol::{DaemonRequest, DaemonResponse};
use crate::daemon::try_request;
use gates::{collect_changed_gate_errors, collect_post_tool_messages, update_circuit_from_output};
use payload::{
    extract_command_field, extract_rel_file, extract_target_file_path, is_circuit_reset_command,
    is_circuit_status_command, is_mutating_file_tool, is_read_only_tool, is_within_root,
    resolve_hook_targets, should_bypass_stop, should_wrap_with_anvil_run,
};

mod session;
mod stop;
mod tools;

use session::*;
use stop::*;
use tools::*;

fn install_git_hook(root: &Path) -> Result<()> {
    let updated = git_install::install_pre_commit_hook(root)?;
    println!(
        "{}",
        if updated {
            "installed `.git/hooks/pre-commit`"
        } else {
            "`.git/hooks/pre-commit` unchanged or no `.git` directory"
        }
    );
    Ok(())
}

/// Executes `anvil hook <event> --adapter <antigravity|claude>`.
pub fn execute(root: &Path, event_raw: &str, adapter_raw: &str) -> Result<()> {
    if event_raw.eq_ignore_ascii_case("install-git") {
        return install_git_hook(root);
    }
    let started = Instant::now();
    let adapter = AdapterKind::parse(adapter_raw)?;
    let event = HookEvent::parse(event_raw)?;
    let mut raw_stdin = String::new();
    io::stdin().read_to_string(&mut raw_stdin)?;

    let input = match adapter {
        AdapterKind::Antigravity => antigravity::parse_input(&raw_stdin, Some(event))?,
        AdapterKind::ClaudeCode => claude_code::parse_input(&raw_stdin, Some(event))?,
    };
    let (effective_root, _) =
        resolve_hook_targets(root, input.cwd.as_deref(), input.tool_input.as_ref());
    let config = AnvilConfig::load_or_default(&effective_root)?;

    capture_session_baselines(&effective_root, &config, &input);
    if event == HookEvent::UserPromptSubmit {
        docs_watch::clear_turn(&effective_root);
        search_guard::clear_turn(&effective_root);
    }
    let mut user_tip = None;
    let outcome = match event {
        HookEvent::SessionStart => handle_session_start(&effective_root, &config),
        HookEvent::UserPromptSubmit | HookEvent::PreInvocation => {
            if effective_root.join(".harness").is_dir() {
                let (outcome, tip) =
                    handle_prompt(&effective_root, &config, &input, event, adapter);
                user_tip = tip;
                outcome
            } else if event == HookEvent::PreInvocation {
                collect_umbrella_inbox_outcome(&effective_root)
            } else {
                HookOutcome::allow()
            }
        }
        HookEvent::PreToolUse => handle_pre_tool_use(&effective_root, &config, &input, adapter),
        HookEvent::PostToolUse => handle_post_tool_use(&effective_root, &config, &input),
        HookEvent::Stop => {
            let bypass = should_bypass_stop(&raw_stdin);
            handle_stop(&effective_root, &config, &input, bypass, adapter)
        }
    };

    let rendered = match adapter {
        AdapterKind::Antigravity => antigravity::render_output(&effective_root, event, &outcome)?,
        AdapterKind::ClaudeCode => claude_code::render_output(&effective_root, event, &outcome)?,
    };
    let rendered = with_user_tip(rendered, event, adapter, user_tip.as_deref());
    println!("{}", serde_json::to_string(&rendered)?);

    if effective_root.join(".harness").is_dir() {
        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let _ = record_event(&effective_root, StatsEvent::HookCall { elapsed_ms });
        if outcome.block_stop {
            let _ = record_event(&effective_root, StatsEvent::StopBlocked);
        }
        if outcome.action == PermissionAction::Ask {
            let _ = record_event(&effective_root, StatsEvent::SecurityPrompt);
        }
    }
    Ok(())
}

/// Prompt bookkeeping plus the standing reminders and the prompt-assist context; the second value
/// is the one-line tip for the user, when there is one.
fn handle_prompt(
    root: &Path,
    config: &AnvilConfig,
    input: &NormalizedHookInput,
    event: HookEvent,
    adapter: AdapterKind,
) -> (HookOutcome, Option<String>) {
    let mut outcome = task_auto::handle_prompt_hook(root, input);
    if event == HookEvent::UserPromptSubmit && adapter == AdapterKind::ClaudeCode {
        outcome.messages.extend(roles::mode_reminder(root));
    }
    let assist = assist::on_prompt(root, config, input);
    outcome.messages.extend(assist.messages);
    (outcome, assist.user_tip)
}

/// Adds the prompt-assist tip as Claude Code's `systemMessage`, the only field shown to the user
/// rather than the model. Antigravity has no such channel, so it never gets a tip.
fn with_user_tip(
    mut rendered: Value,
    event: HookEvent,
    adapter: AdapterKind,
    tip: Option<&str>,
) -> Value {
    if let (HookEvent::UserPromptSubmit, AdapterKind::ClaudeCode, Some(tip)) = (event, adapter, tip)
        && let Some(obj) = rendered.as_object_mut()
    {
        obj.insert("systemMessage".to_owned(), Value::String(format!("Anvil · {tip}")));
    }
    rendered
}

/// Records which files were already dirty so `Stop` only judges work done in this session.
fn capture_session_baselines(root: &Path, config: &AnvilConfig, input: &NormalizedHookInput) {
    let fresh_prompt = input.event == HookEvent::UserPromptSubmit || input.user_prompt.is_some();
    let begins_turn = matches!(
        input.event,
        HookEvent::SessionStart | HookEvent::UserPromptSubmit | HookEvent::PreInvocation
    );
    if !begins_turn {
        return;
    }
    let session = input.session_id.as_deref();
    session_scope::ensure_baseline(root, session, fresh_prompt);
    for rel_sub in collect_subrepo_stop_paths(root, config) {
        let sub_dir = root.join(rel_sub);
        if sub_dir.join(".git").exists() {
            session_scope::ensure_baseline(&sub_dir, session, fresh_prompt);
        }
    }
}

/// Returns the dirty files `Stop` must judge, or an empty list when the turn has nothing to gate.
fn files_to_gate(root: &Path, input: &NormalizedHookInput) -> Vec<String> {
    let changed = git::changed_files(root, DiffScope::WorkingTree).unwrap_or_default();
    let scoped = match session_scope::load_baseline(root, input.session_id.as_deref()) {
        Some(baseline) => baseline.changed_since(root, changed),
        None => changed,
    };
    if task_auto::should_skip_readonly_stop(root, &scoped) {
        return Vec::new();
    }
    scoped
}
