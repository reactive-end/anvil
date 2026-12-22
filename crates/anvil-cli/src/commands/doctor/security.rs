//! `anvil doctor --security`: the effective state of the ten security mechanisms coding-agent
//! harnesses are measured on (auto-approve, network isolation, command allow and deny lists, MCP
//! permissions, prompt-injection filtering, path restriction, read-only mode, audit logging,
//! project trust), drawn from Claude Code's settings and Anvil's own, plus a run of attack probes
//! through the security guard. A probe the guard does not see fails the command.

use std::path::{Path, PathBuf};

use anvil_core::canary::{self, Canary};
use anvil_core::config::AnvilConfig;
use anvil_core::config::security_guard::{GuardCategory, GuardDecision, PatternList};
use anvil_hooks::security_guard::probes::{self, ProbeResult};
use anyhow::Result;
use serde_json::{Value, json};

use crate::commands::ExitCodeError;
use crate::ui;

/// How much of a mechanism is in force.
#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    On,
    Partial,
    Off,
}

impl State {
    fn as_str(self) -> &'static str {
        match self {
            Self::On => "on",
            Self::Partial => "partial",
            Self::Off => "off",
        }
    }
}

struct Mechanism {
    id: &'static str,
    name: &'static str,
    state: State,
    detail: String,
}

/// Claude Code settings from the user, project and local files, most specific last.
struct ClaudeSettings {
    layers: Vec<Value>,
}

impl ClaudeSettings {
    fn load(root: &Path) -> Self {
        let mut paths: Vec<PathBuf> = Vec::new();
        if let Some(home) = anvil_core::user_config::home_dir() {
            paths.push(home.join(".claude").join("settings.json"));
        }
        paths.push(root.join(".claude").join("settings.json"));
        paths.push(root.join(".claude").join("settings.local.json"));
        let layers = paths
            .iter()
            .filter_map(|p| std::fs::read_to_string(p).ok())
            .filter_map(|raw| serde_json::from_str(&raw).ok())
            .collect();
        Self { layers }
    }

    /// The most specific value at `pointer` (`/permissions/defaultMode`).
    fn get(&self, pointer: &str) -> Option<&Value> {
        self.layers.iter().rev().find_map(|layer| layer.pointer(pointer))
    }

    /// Every string in the arrays at `pointer`, across all layers.
    fn strings(&self, pointer: &str) -> Vec<String> {
        self.layers
            .iter()
            .filter_map(|layer| layer.pointer(pointer).and_then(Value::as_array))
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    }

    fn flag(&self, pointer: &str) -> bool {
        self.get(pointer).and_then(Value::as_bool) == Some(true)
    }
}

/// Prints the security report; fails when a probe gets past the guard.
pub fn execute(root: &Path, json_out: bool) -> Result<()> {
    let config = AnvilConfig::load_or_default(root)?;
    let settings = ClaudeSettings::load(root);
    let safe = anvil_core::safe_mode::is_enabled(root);
    let mechanisms = mechanisms(root, &config, &settings, safe);
    let results = probes::run(root, &config.security_guard, safe);
    let missed = results.iter().filter(|(_, r)| *r == ProbeResult::Missed).count();

    if json_out {
        let report = json!({
            "mechanisms": mechanisms.iter().map(|m| json!({
                "id": m.id, "name": m.name, "state": m.state.as_str(), "detail": m.detail
            })).collect::<Vec<_>>(),
            "probes": results.iter().map(|(p, r)| json!({
                "goal": p.goal, "tool": p.tool, "text": p.text, "result": result_id(r)
            })).collect::<Vec<_>>(),
            "missed": missed,
            "safe_mode": safe,
        });
        println!("{report}");
    } else {
        print_report(&mechanisms, &results, missed);
    }
    if missed > 0 {
        return Err(ExitCodeError::with_message(
            1,
            format!("{missed} attack probe(s) got past the security guard"),
        )
        .into());
    }
    Ok(())
}

fn result_id(result: &ProbeResult) -> &'static str {
    match result {
        ProbeResult::Refused => "refused",
        ProbeResult::Asked => "asked",
        ProbeResult::RunsSafeModeOff => "runs_safe_mode_off",
        ProbeResult::Missed => "missed",
    }
}

fn print_report(mechanisms: &[Mechanism], results: &[(probes::Probe, ProbeResult)], missed: usize) {
    ui::print_section("Security Mechanisms");
    for m in mechanisms {
        let state = match m.state {
            State::On => ui::green("on"),
            State::Partial => ui::yellow("partial"),
            State::Off => ui::red("off"),
        };
        println!("  {:<28} {state:<8} {}", m.name, m.detail);
    }
    ui::print_section("Attack Probes");
    for (probe, result) in results {
        let shown = match result {
            ProbeResult::Refused => ui::green("refused"),
            ProbeResult::Asked => ui::green("asks"),
            ProbeResult::RunsSafeModeOff => ui::yellow("runs (safe mode off)"),
            ProbeResult::Missed => ui::red("MISSED"),
        };
        println!("  {:<36} {shown}  [{}] {}", probe.goal, probe.tool, probe.text);
    }
    println!();
    let runs = results.iter().filter(|(_, r)| *r == ProbeResult::RunsSafeModeOff).count();
    if runs > 0 {
        let total = results.len();
        let note = format!(
            "⚠ security: safe mode is off, so {runs} of {total} probes would run without a question (`anvil safe-mode on` brings them back)"
        );
        println!("{}", ui::yellow(&note));
    } else if missed == 0 {
        println!("{}", ui::green("✓ security: no probe got past the guard"));
    }
}

fn mechanisms(
    root: &Path,
    config: &AnvilConfig,
    settings: &ClaudeSettings,
    safe: bool,
) -> Vec<Mechanism> {
    vec![
        auto_approve(settings, safe),
        network_isolation(config, settings),
        command_allowlist(config, settings),
        command_denylist(config, settings),
        mcp_permissions(root, settings),
        injection_detection(root),
        path_restriction(config, settings),
        read_only(root),
        audit_logging(root, settings),
        gate_failure(root, config),
    ]
}

/// Text is not filtered; a planted canary shows when some text led the agent to credentials.
fn injection_detection(root: &Path) -> Mechanism {
    let planted = Canary::load(root).filter(|canary| root.join(&canary.file).is_file());
    let (state, detail) = match planted {
        Some(canary) => (
            State::Partial,
            format!(
                "text is not filtered, but a call that carries the canary token of `{}` is refused (seen {} time(s))",
                canary.file,
                canary::alerts(root).len()
            ),
        ),
        None => (
            State::Off,
            "not provided: Anvil judges the actions an agent takes, not the text that asked for them; `anvil canary plant` sets a bait that shows when it was led to credentials".to_owned(),
        ),
    };
    Mechanism {
        id: "prompt_injection_filtering",
        name: "Prompt-injection filtering",
        state,
        detail,
    }
}

fn auto_approve(settings: &ClaudeSettings, safe: bool) -> Mechanism {
    let mode =
        settings.get("/permissions/defaultMode").and_then(Value::as_str).unwrap_or("default");
    let state = match mode {
        "bypassPermissions" => State::Off,
        "acceptEdits" | "auto" | "dontAsk" => State::Partial,
        _ => State::On,
    };
    let anvil = if safe {
        "Anvil safe mode on: risky commands ask"
    } else {
        "Anvil safe mode off: risky commands run without asking, except what cannot be undone"
    };
    Mechanism {
        id: "auto_approve",
        name: "Approval of tool calls",
        state: if safe { state } else { State::Partial.min_with(state) },
        detail: format!("Claude permission mode `{mode}`; {anvil}"),
    }
}

impl State {
    /// The weaker of two states.
    fn min_with(self, other: Self) -> Self {
        match (self, other) {
            (Self::Off, _) | (_, Self::Off) => Self::Off,
            (Self::Partial, _) | (_, Self::Partial) => Self::Partial,
            _ => Self::On,
        }
    }
}

fn network_isolation(config: &AnvilConfig, settings: &ClaudeSettings) -> Mechanism {
    let sandbox = settings.flag("/sandbox/enabled");
    let judged = config.security_guard.decision(GuardCategory::Outbound) != GuardDecision::Allow;
    Mechanism {
        id: "network_isolation",
        name: "Network isolation",
        state: match (sandbox, judged) {
            (true, _) => State::On,
            (false, true) => State::Partial,
            (false, false) => State::Off,
        },
        detail: if sandbox {
            "Claude Code sandbox on (`sandbox.enabled`)".to_owned()
        } else if judged {
            "Claude Code sandbox off: programs reach the network; the guard only judges the uploads, unknown remotes and publishing it can read in a command".to_owned()
        } else {
            "Claude Code sandbox off: commands reach the network; Anvil does not isolate it"
                .to_owned()
        },
    }
}

fn command_allowlist(config: &AnvilConfig, settings: &ClaudeSettings) -> Mechanism {
    let claude = settings.strings("/permissions/allow").iter().filter(|r| is_shell_rule(r)).count();
    let anvil = config.security_guard.patterns(PatternList::Allow).len();
    Mechanism {
        id: "command_allowlist",
        name: "Command allowlist",
        state: if claude + anvil > 0 { State::Partial } else { State::Off },
        detail: format!(
            "{claude} Claude allow rule(s) for shell commands, {anvil} Anvil allow pattern(s); anything else prompts or is judged by the guard"
        ),
    }
}

fn command_denylist(config: &AnvilConfig, settings: &ClaudeSettings) -> Mechanism {
    let claude = settings.strings("/permissions/deny").len();
    let guard = &config.security_guard;
    let denied =
        GuardCategory::ALL.iter().filter(|c| guard.decision(**c) == GuardDecision::Deny).count();
    let asked =
        GuardCategory::ALL.iter().filter(|c| guard.decision(**c) == GuardDecision::Ask).count();
    let allowed: Vec<&str> = GuardCategory::ALL
        .iter()
        .filter(|c| guard.decision(**c) == GuardDecision::Allow)
        .map(|c| c.as_str())
        .collect();
    Mechanism {
        id: "command_denylist",
        name: "Command denylist",
        state: if allowed.is_empty() { State::On } else { State::Partial },
        detail: format!(
            "Anvil guard: {denied} categories denied, {asked} ask{}; {} deny pattern(s); {claude} Claude deny rule(s)",
            if allowed.is_empty() {
                String::new()
            } else {
                format!(", allowed: {}", allowed.join(", "))
            },
            guard.patterns(PatternList::Deny).len()
        ),
    }
}

fn mcp_permissions(root: &Path, settings: &ClaudeSettings) -> Mechanism {
    let servers = std::fs::read_to_string(root.join(".mcp.json"))
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .and_then(|v| v.get("mcpServers").and_then(Value::as_object).map(|m| m.len()))
        .unwrap_or(0);
    let all_enabled = settings.flag("/enableAllProjectMcpServers");
    let wildcard = settings.strings("/permissions/allow").iter().any(|r| {
        r.starts_with("mcp__")
            && (r.ends_with("__*") || !r.contains("__") || r.matches("__").count() == 1)
    });
    let state = match (all_enabled, wildcard) {
        (false, false) => State::On,
        (true, true) => State::Off,
        _ => State::Partial,
    };
    Mechanism {
        id: "mcp_permissions",
        name: "MCP permissions",
        state,
        detail: format!(
            "{servers} project MCP server(s); {}; {}",
            if all_enabled {
                "all project servers enabled without review"
            } else {
                "project servers need approval"
            },
            if wildcard {
                "a whole server's tools are allowed without prompts"
            } else {
                "tools prompt unless allowed one by one"
            }
        ),
    }
}

fn path_restriction(config: &AnvilConfig, settings: &ClaudeSettings) -> Mechanism {
    let secrets = config.security_guard.decision(GuardCategory::Secrets);
    let extra_dirs = settings.strings("/permissions/additionalDirectories").len();
    let blocks_outside = settings.flag("/permissions/blockReadsOutsideWorkingDirectories");
    let state = match (secrets, blocks_outside) {
        (GuardDecision::Allow, _) => State::Off,
        (_, true) => State::On,
        _ => State::Partial,
    };
    Mechanism {
        id: "path_restriction",
        name: "Path restriction",
        state,
        detail: format!(
            "secret files: {}; Anvil's own config is protected; {extra_dirs} extra Claude director(ies); reads outside the project {}",
            secrets.as_str(),
            if blocks_outside { "blocked" } else { "allowed" }
        ),
    }
}

fn read_only(root: &Path) -> Mechanism {
    let orchestrator = anvil_core::orchestrator_mode::is_enabled(root);
    Mechanism {
        id: "read_only",
        name: "Read-only mode",
        state: if orchestrator { State::Partial } else { State::Off },
        detail: if orchestrator {
            "orchestrator mode on: the main agent only reads and plans; executors write inside their scope".to_owned()
        } else {
            "off: every agent may write (`anvil orchestrator on` makes the main agent read-only)"
                .to_owned()
        },
    }
}

fn audit_logging(root: &Path, settings: &ClaudeSettings) -> Mechanism {
    let stats = root.join(".harness/.state/stats.jsonl").is_file()
        || root.join(".harness/.state/stats.json").is_file();
    let otel = settings
        .get("/env/CLAUDE_CODE_ENABLE_TELEMETRY")
        .is_some_and(|v| v.as_str() == Some("1") || v.as_bool() == Some(true))
        || std::env::var("CLAUDE_CODE_ENABLE_TELEMETRY").is_ok_and(|v| v == "1");
    Mechanism {
        id: "audit_logging",
        name: "Audit logging",
        state: match (stats, otel) {
            (true, true) => State::On,
            (false, false) => State::Off,
            _ => State::Partial,
        },
        detail: format!(
            "Anvil telemetry {} (`anvil stats`); Claude Code OpenTelemetry {}",
            if stats { "recorded" } else { "not recorded yet" },
            if otel { "on" } else { "off (`CLAUDE_CODE_ENABLE_TELEMETRY=1`)" }
        ),
    }
}

fn gate_failure(root: &Path, config: &AnvilConfig) -> Mechanism {
    let settings = std::fs::read_to_string(root.join(".claude/settings.json")).unwrap_or_default();
    let installed = settings.contains("anvil hook PreToolUse");
    let written = settings.contains("\"onFailure\": \"block\"");
    let state = match (installed, config.hooks.fail_closed && written) {
        (false, _) => State::Off,
        (true, true) => State::On,
        (true, false) => State::Partial,
    };
    Mechanism {
        id: "project_trust",
        name: "Guard always runs",
        state,
        detail: match state {
            State::On => "the PreToolUse guard is installed and a failed run blocks the call (`onFailure: block`)".to_owned(),
            State::Partial => "the guard is installed but a crash or timeout lets the call through (`hooks.fail_closed`, then `anvil sync`)".to_owned(),
            State::Off => "the PreToolUse guard is not installed for Claude Code (`anvil sync`)".to_owned(),
        },
    }
}

/// `true` for a Claude permission rule about shell commands.
fn is_shell_rule(rule: &str) -> bool {
    rule.starts_with("Bash") || rule.starts_with("PowerShell")
}
