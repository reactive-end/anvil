//! PreToolUse security guardrails: destructive shell prompts, secret files, and generated Godot metadata.
//!
//! The guard is a safety net against accidents, not a sandbox: it inspects command text only, so
//! scripts on disk and dynamically built commands remain the job of the host permission system.

use std::path::Path;

use anvil_adapters::contract::{HookOutcome, NormalizedHookInput};
use anvil_core::config::security_guard::{
    GuardCategory, GuardDecision, PatternList, SecurityGuardConfig,
};
use anvil_core::safe_mode;

use super::payload::{extract_rel_file, is_mutating_file_tool, strip_tool_namespace};
use super::shell::dirs::{join, with_directories};
use super::shell::{Risk, destructive, expand, git, outbound, secrets};
use inputs::{GuardText, TextKind};

/// What the guard decided about one tool call, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    pub decision: GuardDecision,
    /// Category of the risk that drove the decision; absent for patterns and fixed rules.
    pub category: Option<GuardCategory>,
    /// What it destroys cannot be brought back; see [`Risk::catastrophic`].
    pub catastrophic: bool,
    /// Message shown to the user (empty when nothing was found).
    pub reason: String,
}

impl Verdict {
    fn new(decision: GuardDecision, category: Option<GuardCategory>, reason: String) -> Self {
        Self { decision, category, catastrophic: false, reason }
    }

    fn allow() -> Self {
        Self::new(GuardDecision::Allow, None, String::new())
    }
}

/// A risk plus the text it was found in.
struct Found {
    risk: Risk,
    subject: String,
}

/// Evaluates `PreToolUse` security guardrails before tool execution.
pub fn check_security_guard(
    root: &Path,
    config: &SecurityGuardConfig,
    input: &NormalizedHookInput,
) -> Option<HookOutcome> {
    outcome_for(evaluate(root, config, input), safe_mode::is_enabled(root))
}

/// The hook outcome of `verdict`. With safe mode off Anvil never asks: a risk category that would
/// ask lets the call through, and everything else that would ask (what nothing can bring back,
/// reading secrets, code nobody can inspect, ask patterns, the guard's self-protection) is refused
/// so the agent goes on without it.
pub fn outcome_for(verdict: Verdict, safe: bool) -> Option<HookOutcome> {
    match (verdict.decision, verdict.category) {
        (GuardDecision::Allow, _) => None,
        (GuardDecision::Ask, category) if !safe => {
            let runs = category.is_some_and(|c| !refused_unasked(c, verdict.catastrophic));
            (!runs).then(|| {
                HookOutcome::deny(format!(
                    "{} Safe mode is off, so Anvil refuses this instead of asking: go on without it, or leave it for the user.",
                    verdict.reason
                ))
            })
        }
        (GuardDecision::Ask, _) => Some(HookOutcome::ask(verdict.reason)),
        (GuardDecision::Deny, _) => Some(HookOutcome::deny(verdict.reason)),
    }
}

/// Decides what happens to `input`: deny patterns, then self-protection and fixed rules, then allow
/// patterns, ask patterns, and finally the decision of the risk category.
pub fn evaluate(root: &Path, config: &SecurityGuardConfig, input: &NormalizedHookInput) -> Verdict {
    let texts = inputs::guard_texts(input);
    let raw: Vec<&str> = texts.iter().map(|t| t.text).collect();
    if let Some(pattern) = config.first_match(PatternList::Deny, &raw) {
        return Verdict::new(
            GuardDecision::Deny,
            None,
            format!(
                "Security Guard blocked a command matching the deny pattern `{pattern}`. Run it yourself, or drop the pattern with `anvil guard remove '{pattern}'`."
            ),
        );
    }
    let session = session_dir(root, input);
    if let Some(what) = protected::describe(root, &session, input, &texts) {
        return Verdict::new(
            GuardDecision::Ask,
            None,
            format!(
                "Security Guard requires confirmation before {what}; only the user should do this."
            ),
        );
    }
    if let Some(blocked) = generated_file_block(root, input) {
        return blocked;
    }
    if let Some(pattern) = config.first_match(PatternList::Allow, &raw) {
        let reason = format!("matches the allow pattern `{pattern}`");
        return Verdict::new(GuardDecision::Allow, None, reason);
    }
    if let Some(pattern) = config.first_match(PatternList::Ask, &raw) {
        let reason = format!(
            "Security Guard requires confirmation: the command matches the ask pattern `{pattern}`."
        );
        return Verdict::new(GuardDecision::Ask, None, reason);
    }
    strictest(config, find_risks(root, &session, input, &texts))
        .map_or_else(Verdict::allow, |found| verdict_for(config, &found))
}

/// Builds the `tool_input` that makes `text` reach the guard the way `tool_name` would send it:
/// MCP tools get both a shell-like and a SQL-like field, file tools a path, others a command.
pub fn tool_input_for(tool_name: &str, text: &str) -> serde_json::Value {
    if inputs::is_mcp_tool(Some(tool_name)) {
        return serde_json::json!({ "cli_command": text, "sql": text });
    }
    let is_file_tool =
        secret_files::is_file_read_tool(Some(tool_name)) || is_mutating_file_tool(Some(tool_name));
    if is_file_tool {
        return serde_json::json!({ "file_path": text });
    }
    serde_json::json!({ "command": text })
}

/// Returns `true` when any git invocation reachable from `cmd` disables repository hooks.
pub fn bypasses_git_hooks(cmd: &str) -> bool {
    expand::expand(cmd).invocations.iter().any(git::bypasses_git_hooks)
}

fn generated_file_block(root: &Path, input: &NormalizedHookInput) -> Option<Verdict> {
    if !is_mutating_file_tool(input.tool_name.as_deref()) {
        return None;
    }
    let rel = extract_rel_file(root, input.tool_input.as_ref())?;
    is_godot_generated_file(&rel).then(|| {
        Verdict::new(
            GuardDecision::Deny,
            None,
            format!(
                "Security Guard blocked direct edit to Godot-generated metadata `{rel}`. Run `godot --headless --import` instead."
            ),
        )
    })
}

fn find_risks(
    root: &Path,
    session: &str,
    input: &NormalizedHookInput,
    texts: &[GuardText<'_>],
) -> Vec<Found> {
    let mut found = Vec::new();
    for text in texts {
        let risks = match text.kind {
            TextKind::Shell => describe_shell(root, session, text.text, shell_of(input)),
            TextKind::Query => destructive::describe_query(
                text.text,
                destructive::sql::is_database_tool(input.tool_name.as_deref()),
            )
            .into_iter()
            .collect(),
        };
        let subject = snippet(text.text);
        found.extend(risks.into_iter().map(|risk| Found { risk, subject: subject.clone() }));
    }
    found.extend(secret_files::describe(root, input));
    found
}

/// The shell a tool runs its command in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShellKind {
    /// Claude Code's `Bash` tool: a POSIX shell (Git Bash on Windows).
    Posix,
    /// Claude Code's `PowerShell` tool.
    PowerShell,
    /// Any other host's shell tool: read so both kinds are covered.
    Unknown,
}

fn shell_of(input: &NormalizedHookInput) -> ShellKind {
    match strip_tool_namespace(input.tool_name.as_deref()) {
        Some("Bash") => ShellKind::Posix,
        Some("PowerShell") => ShellKind::PowerShell,
        _ => ShellKind::Unknown,
    }
}

/// The folder the session's shell is in: relative to `root` (empty for `root` itself) or absolute.
fn session_dir(root: &Path, input: &NormalizedHookInput) -> String {
    let Some(cwd) = input.cwd.as_deref().map(Path::new) else {
        return String::new();
    };
    cwd.strip_prefix(root).unwrap_or(cwd).to_string_lossy().replace('\\', "/")
}

fn describe_shell(root: &Path, session: &str, cmd: &str, shell: ShellKind) -> Vec<Risk> {
    let expansion = match shell {
        ShellKind::Posix => expand::expand_posix(cmd),
        ShellKind::PowerShell => expand::expand_powershell(cmd),
        ShellKind::Unknown => expand::expand(cmd),
    };
    let secret = |desc| Risk::new(GuardCategory::Secrets, desc);
    let mut risks = Vec::new();
    let mut before: Option<&expand::Invocation> = None;
    for (inv, dir) in with_directories(&expansion.invocations) {
        // A directory only the shell knows is read as the session's.
        let dir = dir.and_then(|dir| join(Some(session), &dir)).filter(|dir| dir != ".");
        let dir = dir.as_deref().unwrap_or(session);
        let risk = destructive::describe(root, dir, inv)
            .or_else(|| destructive::describe_method(root, dir, before?, inv))
            .or_else(|| secrets::describe(inv).map(secret));
        risks.extend(risk);
        risks.extend(outbound::describe(root, dir, inv, &expansion.invocations));
        before = Some(inv);
    }
    let code_reads = expansion.inline_code.iter().filter_map(|code| secrets::describe_code(code));
    risks.extend(code_reads.map(secret));
    risks.extend(expansion.inline_code.iter().filter_map(|code| outbound::describe_code(code)));
    risks.extend(expansion.opaque.map(|desc| Risk::new(GuardCategory::Opaque, desc)));
    risks
}

/// The risk whose configured decision is the most restrictive. Among equals, one that is refused
/// while safe mode is off comes first, then the first found.
fn strictest(config: &SecurityGuardConfig, found: Vec<Found>) -> Option<Found> {
    let rank = |f: &Found| {
        let decision = match config.decision(f.risk.category) {
            GuardDecision::Deny => 2,
            GuardDecision::Ask => 1,
            GuardDecision::Allow => 0,
        };
        (decision, refused_unasked(f.risk.category, f.risk.catastrophic))
    };
    found.into_iter().fold(None, |best, next| match best {
        Some(current) if rank(&current) >= rank(&next) => Some(current),
        _ => Some(next),
    })
}

/// Whether a risk is refused, not run, while safe mode is off and nobody is asked.
fn refused_unasked(category: GuardCategory, catastrophic: bool) -> bool {
    catastrophic || matches!(category, GuardCategory::Secrets | GuardCategory::Opaque)
}

fn verdict_for(config: &SecurityGuardConfig, found: &Found) -> Verdict {
    let category = found.risk.category;
    let name = category.as_str();
    let (desc, subject) = (found.risk.desc, &found.subject);
    let decision = config.decision(category);
    let reason = match decision {
        GuardDecision::Allow => format!("the `{name}` category is set to allow ({desc})"),
        GuardDecision::Ask => {
            format!("Security Guard requires confirmation before {desc} (`{subject}`).")
        }
        GuardDecision::Deny => format!(
            "Security Guard blocked {desc} (`{subject}`). Run it yourself, or relax it with `anvil guard set {name} ask`."
        ),
    };
    let verdict = Verdict::new(decision, Some(category), reason);
    Verdict { catastrophic: found.risk.catastrophic, ..verdict }
}

/// Shortens `text` for messages: one line, at most 100 characters, no backticks.
fn snippet(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ").replace('`', "'");
    match flat.char_indices().nth(100) {
        Some((cut, _)) => format!("{}...", &flat[..cut]),
        None => flat,
    }
}

fn is_godot_generated_file(rel: &str) -> bool {
    let lower = rel.replace('\\', "/").to_ascii_lowercase();
    lower.starts_with(".godot/") || lower.contains("/.godot/") || lower.ends_with(".import")
}

pub mod inputs;
pub mod probes;
mod protected;
mod secret_files;

#[cfg(test)]
mod bypass_tests;
#[cfg(test)]
mod properties;
#[cfg(test)]
mod tests;
