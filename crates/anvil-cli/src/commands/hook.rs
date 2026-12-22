//! `anvil hook`: unified Antigravity & Claude Code hook dispatcher.

mod backend_db;
mod docs_gate;
mod docs_watch;
mod gates;
pub mod git_install;
mod memory_recall;
mod search_guard;
mod stop_holds;
mod task_auto;
mod texts;
mod token_guard;
mod token_guard_shell;

pub(crate) use anvil_hooks::error_log;
pub use anvil_hooks::security_guard;
use anvil_hooks::{
    brief_mode, executors, payload, roles, roles_shell, safe_mode, session_scope, shell,
    token_guard_media,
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

use crate::commands::ExitCodeError;
use crate::commands::prompt::assist;
use crate::daemon::protocol::{DaemonRequest, DaemonResponse};
use crate::daemon::try_request;
use gates::{collect_changed_gate_errors, collect_post_tool_messages, update_circuit_from_output};
use payload::{
    extract_command_field, extract_rel_file, extract_target_file_path, is_circuit_reset_command,
    is_circuit_status_command, is_inspection_command, is_machine_install_command,
    is_mutating_file_tool, is_read_only_tool, is_within_root, resolve_hook_targets,
    should_wrap_with_anvil_run,
};

mod interrupt;
mod output;
mod session;
mod stop;
mod tools;

use interrupt::*;
use output::*;
use session::*;
use stop::*;
use tools::*;

fn install_git_hook(root: &Path) -> Result<()> {
    let changed = git_install::install_git_hooks(root)?;
    for name in changed.iter().filter_map(|path| path.file_name()) {
        println!("installed `.git/hooks/{}`", name.to_string_lossy());
    }
    if changed.is_empty() {
        println!("git hooks unchanged or no `.git` directory");
    }
    Ok(())
}

/// Exit status that makes the agent host block the tool call and show stderr to the model.
const BLOCKING_EXIT_CODE: i32 = 2;

/// Executes `anvil hook <event> --adapter <antigravity|claude>`.
///
/// `PreToolUse` fails closed: when the hook cannot evaluate a call (unreadable payload, internal
/// error, panic) the user is asked to confirm instead of the call running unchecked. A host treats
/// any exit status other than 2 as non-blocking, so an error must never surface as a plain failure.
pub fn execute(root: &Path, event_raw: &str, adapter_raw: &str) -> Result<()> {
    if event_raw.eq_ignore_ascii_case("install-git") {
        return install_git_hook(root);
    }
    let adapter = AdapterKind::parse(adapter_raw)?;
    let event = HookEvent::parse(event_raw)?;
    if event == HookEvent::PreToolUse {
        install_blocking_panic_hook();
    }
    let mut raw_stdin = String::new();
    let result = io::stdin()
        .read_to_string(&mut raw_stdin)
        .map_err(anyhow::Error::from)
        .and_then(|_| run_hook(root, event, adapter, &raw_stdin));
    match result {
        Err(err) if event == HookEvent::PreToolUse => fail_closed(root, adapter, &err),
        other => other,
    }
}

/// A panic in `PreToolUse` exits with the blocking status: with `panic = "abort"` the process
/// would otherwise end with a status the host ignores and the call would run unchecked.
fn install_blocking_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        eprintln!("anvil hook could not evaluate this tool call (internal error: {info}); blocked");
        std::process::exit(BLOCKING_EXIT_CODE);
    }));
}

/// Asks the user to confirm a tool call the hook could not evaluate.
fn fail_closed(root: &Path, adapter: AdapterKind, err: &anyhow::Error) -> Result<()> {
    error_log::log_hook_error(root, "PreToolUse", &format!("{err:#}"));
    let outcome = HookOutcome::ask(format!(
        "Anvil could not evaluate this tool call, so the security guard did not run ({err:#}). \
         Confirm only if the call is safe."
    ));
    let rendered = match adapter {
        AdapterKind::Antigravity => {
            antigravity::render_output(root, HookEvent::PreToolUse, &outcome)
        }
        AdapterKind::ClaudeCode => {
            claude_code::render_output(root, HookEvent::PreToolUse, &outcome)
        }
    };
    match rendered.and_then(|value| Ok(serde_json::to_string(&value)?)) {
        Ok(text) => {
            println!("{text}");
            Ok(())
        }
        Err(render_err) => Err(ExitCodeError::with_message(
            BLOCKING_EXIT_CODE,
            format!(
                "anvil hook could not evaluate this tool call ({err:#}; {render_err:#}); blocked"
            ),
        )
        .into()),
    }
}

/// Loads the repository config. An invalid file must not switch the guards off, so the hook keeps
/// running on the last config that was valid (its deny patterns included), or on the defaults when
/// none was kept, and tells the agent what to fix. `PreToolUse` output carries no context,
/// so there the warning goes to the inbox and reaches the agent with the next tool result.
fn load_hook_config(root: &Path, event: HookEvent) -> (AnvilConfig, Option<InboxMessage>) {
    match AnvilConfig::load_or_default(root) {
        Ok(config) => {
            if matches!(event, HookEvent::SessionStart | HookEvent::UserPromptSubmit) {
                AnvilConfig::keep_last_good(root);
            }
            (config, None)
        }
        Err(err) => {
            error_log::log_hook_error(root, "config", &format!("{err:#}"));
            let kept = AnvilConfig::load_last_good(root);
            let source = if kept.is_some() { "last valid" } else { "default" };
            let config = kept.unwrap_or_default();
            let warning = InboxMessage::new(
                "anvil-config",
                MessageLevel::Error,
                format!(
                    "{err:#}. Anvil hooks run on the {source} settings until \
                     `.harness/config.json` is valid JSON again; it has to be fixed before other work."
                ),
                Some(".harness/config.json".to_owned()),
            );
            if event != HookEvent::PreToolUse {
                return (config, Some(warning));
            }
            if let Err(push_err) = anvil_adapters::inbox::push_messages(root, &[warning]) {
                error_log::log_hook_error(root, "config", &format!("{push_err:#}"));
            }
            (config, None)
        }
    }
}

fn run_hook(root: &Path, event: HookEvent, adapter: AdapterKind, raw_stdin: &str) -> Result<()> {
    let started = Instant::now();
    let input = match adapter {
        AdapterKind::Antigravity => antigravity::parse_input(raw_stdin, Some(event))?,
        AdapterKind::ClaudeCode => claude_code::parse_input(raw_stdin, Some(event))?,
    };
    let (effective_root, _) =
        resolve_hook_targets(root, input.cwd.as_deref(), input.tool_input.as_ref());
    let (config, config_warning) = load_hook_config(&effective_root, event);

    capture_session_baselines(&effective_root, &config, &input);
    if begins_user_turn(&effective_root, &input) {
        docs_watch::clear_turn(&effective_root);
        search_guard::clear_turn(&effective_root);
        clear_holds(&effective_root, &config, input.session_id.as_deref());
    }
    let mut user_tip = None;
    let mut outcome = match event {
        HookEvent::SessionStart => handle_session_start(
            &effective_root,
            &config,
            input.session_id.as_deref(),
            input.details.session_source.as_deref(),
        ),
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
        HookEvent::PostToolUse | HookEvent::PostToolUseFailure => {
            handle_post_tool_use(&effective_root, &config, &input)
        }
        HookEvent::Stop => {
            handle_stop(&effective_root, &config, &input, StopCall::of(raw_stdin), adapter)
        }
        HookEvent::PreSkillShellCommand => check_skill_shell(&effective_root, &config, &input),
        HookEvent::Interrupt => record_interrupt(&effective_root, &input),
    };

    outcome.messages.extend(config_warning);
    let rendered = match adapter {
        AdapterKind::Antigravity => antigravity::render_output(&effective_root, event, &outcome)?,
        AdapterKind::ClaudeCode => claude_code::render_output(&effective_root, event, &outcome)?,
    };
    let rendered = with_user_tip(rendered, event, adapter, user_tip.as_deref());
    println!("{}", serde_json::to_string(&rendered)?);

    record_hook_stats(&effective_root, &input, &outcome, started);
    Ok(())
}

/// Telemetry of one hook run: its latency, a blocked stop or a finished turn, a security prompt.
fn record_hook_stats(
    root: &Path,
    input: &NormalizedHookInput,
    outcome: &HookOutcome,
    started: Instant,
) {
    if !root.join(".harness").is_dir() {
        return;
    }
    let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let _ = record_event(root, StatsEvent::HookCall { elapsed_ms });
    if outcome.block_stop {
        let _ = record_event(root, StatsEvent::StopBlocked);
    } else if input.event == HookEvent::Stop
        && let Some(model) = input.details.model.clone()
    {
        let _ = record_event(root, StatsEvent::TurnEnded { model });
    }
    if outcome.action == PermissionAction::Ask {
        let _ = record_event(root, StatsEvent::SecurityPrompt);
    }
}

/// Where the text of the prompt that began the current turn is kept, to tell an Antigravity
/// `PreInvocation` that starts a turn from one that continues it.
const TURN_PROMPT_FILE: &str = ".harness/.state/turn-prompt.json";

/// `true` when this hook begins a turn the user started: Claude Code's `UserPromptSubmit`, or an
/// Antigravity `PreInvocation` carrying a user text that differs from the last one. A notification
/// the harness injects (`<task-notification>`) continues the user's turn.
fn begins_user_turn(root: &Path, input: &NormalizedHookInput) -> bool {
    let prompt = input.user_prompt.as_deref();
    if prompt.is_some_and(assist::is_injected) {
        return false;
    }
    match input.event {
        HookEvent::UserPromptSubmit => true,
        HookEvent::PreInvocation => prompt.is_some_and(|text| {
            let current = serde_json::json!({ "session": input.session_id, "prompt": text });
            let path = root.join(TURN_PROMPT_FILE);
            let last = std::fs::read_to_string(&path).ok();
            let changed = last.and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
                != Some(current.clone());
            if changed && root.join(".harness").is_dir() {
                let _ = anvil_core::fs_util::atomic_write(&path, current.to_string().as_bytes());
            }
            changed
        }),
        _ => false,
    }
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
        outcome.messages.extend(interrupted_turn_notice(root, input));
    }
    // Both adapters: an Antigravity prompt is the PreInvocation that carries the user's text.
    let from_user = (event == HookEvent::UserPromptSubmit || input.user_prompt.is_some())
        && !input.user_prompt.as_deref().is_some_and(assist::is_injected);
    if from_user {
        outcome.messages.extend(safe_mode::reminder(root));
        outcome.messages.extend(brief_mode::reminder(root, input.session_id.as_deref()));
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

/// The turn that begins may be held again, in the repository and in its subrepos.
fn clear_holds(root: &Path, config: &AnvilConfig, session: Option<&str>) {
    stop_holds::reset(root, session);
    for rel_sub in collect_subrepo_stop_paths(root, config) {
        stop_holds::reset(&root.join(rel_sub), session);
    }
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
    docs_gate::begin(root, session);
    for rel_sub in collect_subrepo_stop_paths(root, config) {
        let sub_dir = root.join(rel_sub);
        if sub_dir.join(".git").exists() {
            session_scope::ensure_baseline(&sub_dir, session, fresh_prompt);
            docs_gate::begin(&sub_dir, session);
        }
    }
}

/// The dirty files this session changed; an error when a Git repository cannot list them. A folder
/// without Git has none to list.
fn session_changes(root: &Path, input: &NormalizedHookInput) -> Result<Vec<String>> {
    let changed = match git::changed_files(root, DiffScope::WorkingTree) {
        Err(err) if root.join(".git").exists() => return Err(err),
        listed => listed.unwrap_or_default(),
    };
    Ok(match session_scope::load_baseline(root, input.session_id.as_deref()) {
        Some(baseline) => baseline.changed_since(root, changed),
        None => changed,
    })
}

/// Returns the dirty files `Stop` must judge, or an empty list when the turn has nothing to gate.
fn files_to_gate(root: &Path, input: &NormalizedHookInput) -> Result<Vec<String>> {
    let scoped = session_changes(root, input)?;
    let read_only = task_auto::should_skip_readonly_stop(root, &scoped);
    Ok(if read_only { Vec::new() } else { scoped })
}

#[cfg(test)]
mod turn_tests {
    use anvil_adapters::antigravity;
    use serde_json::json;

    use super::*;

    fn pre_invocation(prompt: &str) -> NormalizedHookInput {
        let payload =
            json!({ "hookEventName": "PreInvocation", "sessionId": "s1", "userPrompt": prompt });
        antigravity::parse_input(&payload.to_string(), None).expect("parse")
    }

    #[test]
    fn an_antigravity_turn_begins_when_the_user_text_changes() {
        let dir = tempfile::tempdir().expect("tmp");
        let root = dir.path();
        std::fs::create_dir_all(root.join(".harness/.state")).expect("state dir");
        assert!(begins_user_turn(root, &pre_invocation("fix the login")));
        assert!(!begins_user_turn(root, &pre_invocation("fix the login")), "same turn");
        assert!(begins_user_turn(root, &pre_invocation("now the logout")));
    }
}
