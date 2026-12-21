//! `Interrupt` and `PreSkillShellCommand`: the Claude Code events that bypass the usual turn and
//! tool flow. An interrupted turn never reaches `Stop`, so its end-of-turn checks are owed to the
//! next prompt; a skill's inline shell command never reaches `PreToolUse`, so the security guard
//! judges it here.

use super::*;

/// Where an interrupted turn waits for the next prompt to say its checks did not run.
const INTERRUPTED_FILE: &str = ".harness/.state/interrupted.json";

/// Files named in the notice before it says "and N more".
const NAMED_FILES: usize = 5;

#[derive(serde::Serialize, serde::Deserialize)]
struct Interrupted {
    session: Option<String>,
    source: String,
    reason: String,
}

/// Records an interrupted turn: the stats count it and the next prompt of the session learns
/// that `Stop` did not check what the turn changed. A rewind is left out: it takes the turn back.
pub(super) fn record_interrupt(root: &Path, input: &NormalizedHookInput) -> HookOutcome {
    if !root.join(".harness").is_dir() {
        return HookOutcome::allow();
    }
    let source = input.details.interrupt_source.clone().unwrap_or_else(|| "unknown".to_owned());
    let reason = input.details.interrupt_reason.clone().unwrap_or_else(|| "other".to_owned());
    let _ = record_event(
        root,
        StatsEvent::Interrupted { source: source.clone(), reason: reason.clone() },
    );
    if reason != "rewind" {
        let state = Interrupted { session: input.session_id.clone(), source, reason };
        if let Ok(json) = serde_json::to_string(&state) {
            let _ =
                anvil_core::fs_util::atomic_write(&root.join(INTERRUPTED_FILE), json.as_bytes());
        }
    }
    HookOutcome::allow()
}

/// The notice owed by an interrupted turn of this session, consumed once: which files it changed
/// that `Stop` never checked. `None` when no turn was interrupted or it changed nothing.
pub(super) fn interrupted_turn_notice(
    root: &Path,
    input: &NormalizedHookInput,
) -> Option<InboxMessage> {
    let path = root.join(INTERRUPTED_FILE);
    let state: Interrupted = serde_json::from_str(&std::fs::read_to_string(&path).ok()?).ok()?;
    if state.session.is_some() && state.session != input.session_id {
        return None;
    }
    let _ = std::fs::remove_file(&path);
    let files = files_to_gate(root, input).unwrap_or_default();
    if files.is_empty() {
        return None;
    }
    let mut named: Vec<String> = files.iter().take(NAMED_FILES).map(|f| format!("`{f}`")).collect();
    if files.len() > NAMED_FILES {
        named.push(format!("and {} more", files.len() - NAMED_FILES));
    }
    let who = match state.source.as_str() {
        "user" => "the user",
        "session" => "another session",
        "system" => "the system",
        _ => "an interrupt",
    };
    Some(InboxMessage::new(
        "interrupted-turn",
        MessageLevel::Warning,
        format!(
            "The previous turn was stopped by {who} ({}) before Anvil's end-of-turn checks ran, so these changes were never checked: {}. Run `anvil check` before you build on them.",
            state.reason,
            named.join(", ")
        ),
        None,
    ))
}

/// Runs the security guard on a skill's inline shell command. The hook can only refuse, so a
/// command the guard would ask about is refused with that reason: the person can run it.
pub(super) fn check_skill_shell(
    root: &Path,
    config: &AnvilConfig,
    input: &NormalizedHookInput,
) -> HookOutcome {
    let skill = input.details.skill.as_deref().unwrap_or("a skill");
    let refused = |reason: String| {
        if root.join(".harness").is_dir() {
            let _ = record_event(root, StatsEvent::SkillShellRefused);
        }
        HookOutcome::deny(format!("Anvil refused an inline shell command of `{skill}`: {reason}"))
    };
    if let Some((_, cmd)) = extract_command_field(input.tool_input.as_ref())
        && security_guard::bypasses_git_hooks(cmd)
    {
        return refused("the `--no-verify` bypass flag skips the git hooks.".to_owned());
    }
    match security_guard::check_security_guard(root, &config.security_guard, input) {
        Some(outcome) if matches!(outcome.action, PermissionAction::Deny) => {
            refused(outcome.reason.unwrap_or_else(|| "the security guard denies it.".to_owned()))
        }
        Some(outcome) if matches!(outcome.action, PermissionAction::Ask) => refused(format!(
            "{} A skill cannot ask for it as it loads; run the command yourself if you want it.",
            outcome.reason.unwrap_or_else(|| "the security guard asks before it runs.".to_owned())
        )),
        _ => HookOutcome::allow(),
    }
}
