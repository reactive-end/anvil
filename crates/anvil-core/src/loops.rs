//! Unattended loops (`anvil loop`): an agent is run again and again toward a goal until a
//! machine-checkable condition passes, inside explicit budgets, with a kill switch and a trace of
//! every iteration. The spec is committed (`.harness/loops/<name>.json`); its state is not
//! (`.harness/.state/loops/<name>/`).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::fs_util::atomic_write;

/// What a loop works toward and the limits it works within.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoopSpec {
    /// What the agent works toward, in plain words.
    pub goal: String,
    /// The agent's command line; `{prompt}` is replaced by the iteration's prompt (as one
    /// argument). Without `{prompt}` the prompt goes to the agent's stdin.
    pub agent: Vec<String>,
    /// Shell command that exits 0 once the goal is met: the stop condition.
    pub done_when: String,
    /// Independent check that must also pass before the loop counts as done (`anvil check`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verifier: Option<String>,
    /// Extra instructions added to every prompt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instructions: Option<String>,
    #[serde(default = "default_max_iterations")]
    pub max_iterations: u32,
    #[serde(default = "default_max_minutes")]
    pub max_minutes: u64,
    /// Spend limit in USD, read from the agent's JSON output when it reports one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_cost_usd: Option<f64>,
    /// Token limit, read from the agent's JSON output when it reports usage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u64>,
    /// The loop halts when the check fails the same way this many times in a row.
    #[serde(default = "default_same_failure_limit")]
    pub same_failure_limit: u32,
}

fn default_max_iterations() -> u32 {
    5
}
fn default_max_minutes() -> u64 {
    60
}
fn default_same_failure_limit() -> u32 {
    3
}

/// The agent command line of a known agent: `claude` (Claude Code) or `codex` (Codex CLI).
pub fn agent_preset(name: &str) -> Option<Vec<String>> {
    let args: &[&str] = match name {
        "claude" => &["claude", "-p", "{prompt}", "--output-format", "json"],
        "codex" => &["codex", "exec", "{prompt}"],
        _ => return None,
    };
    Some(args.iter().map(|a| (*a).to_owned()).collect())
}

/// Why a loop ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoopEnd {
    /// The stop condition (and the verifier) passed.
    Done,
    /// `anvil loop stop` asked it to.
    Stopped,
    /// Out of iterations, time, money or tokens.
    Budget,
    /// The check failed the same way too many times in a row.
    Stuck,
    /// Iterations changed nothing in the working tree.
    NoProgress,
    /// The agent itself kept failing (could not start, crashed, printed nothing).
    AgentFailed,
    /// The agent said that only a person can clear what stands in its way.
    Blocked,
}

impl LoopEnd {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Stopped => "stopped",
            Self::Budget => "budget",
            Self::Stuck => "stuck",
            Self::NoProgress => "no_progress",
            Self::AgentFailed => "agent_failed",
            Self::Blocked => "blocked",
        }
    }
}

/// One iteration, as written to `trace.jsonl`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TraceEntry {
    pub iteration: u32,
    pub started_at: DateTime<Utc>,
    pub duration_ms: u64,
    pub agent_exit: i32,
    /// Whether the working tree changed during the iteration (`None` outside git).
    pub changed: Option<bool>,
    pub cost_usd: Option<f64>,
    pub tokens: Option<u64>,
    pub done_when_exit: i32,
    pub verifier_exit: Option<i32>,
    /// Fingerprint of how the check failed; empty once it passes.
    pub failure: String,
    /// What the agent told the loop in its closing message.
    #[serde(flatten)]
    pub report: AgentReport,
}

/// Starts the line in which an agent says that only a person can clear what stops it.
pub const BLOCKED_MARK: &str = "ANVIL-BLOCKED:";
/// Starts a line with a problem worth telling the next iteration and the person.
pub const NOTE_MARK: &str = "ANVIL-NOTE:";
/// Notes kept from one iteration, and the characters kept of each.
const MAX_NOTES: usize = 5;
const MAX_NOTE_CHARS: usize = 300;

/// What an agent told the loop in its closing message. It travels in the text the agent prints, so
/// it needs no tool and no permission that an unattended agent may lack.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentReport {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

/// `.harness/loops/<name>.json`.
pub fn spec_path(root: &Path, name: &str) -> PathBuf {
    root.join(".harness").join("loops").join(format!("{name}.json"))
}

/// `.harness/.state/loops/<name>/`.
pub fn state_dir(root: &Path, name: &str) -> PathBuf {
    root.join(".harness").join(".state").join("loops").join(name)
}

/// The kill switch: while this file exists the loop stops at its next check.
pub fn stop_file(root: &Path, name: &str) -> PathBuf {
    state_dir(root, name).join("STOP")
}

/// Loop names are file names: letters, digits, `-` and `_`.
pub fn validate_name(name: &str) -> Result<()> {
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        bail!("loop names use letters, digits, `-` and `_` (got `{name}`)");
    }
    Ok(())
}

pub fn load(root: &Path, name: &str) -> Result<LoopSpec> {
    validate_name(name)?;
    let path = spec_path(root, name);
    let raw = std::fs::read_to_string(&path)
        .with_context(|| format!("loop `{name}` not found at {}", path.display()))?;
    let spec: LoopSpec = serde_json::from_str(&raw)
        .with_context(|| format!("invalid loop spec {}", path.display()))?;
    if spec.agent.is_empty() || spec.done_when.trim().is_empty() || spec.goal.trim().is_empty() {
        bail!("loop `{name}` needs a goal, an agent command and a `done_when` check");
    }
    Ok(spec)
}

pub fn save(root: &Path, name: &str, spec: &LoopSpec) -> Result<PathBuf> {
    validate_name(name)?;
    let path = spec_path(root, name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    atomic_write(&path, format!("{}\n", serde_json::to_string_pretty(spec)?).as_bytes())?;
    Ok(path)
}

/// Names of the loops defined in this repository.
pub fn list(root: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(root.join(".harness").join("loops")) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            (path.extension().and_then(|x| x.to_str()) == Some("json"))
                .then(|| path.file_stem()?.to_str().map(str::to_owned))
                .flatten()
        })
        .collect();
    names.sort();
    names
}

/// The iterations recorded for the loop's last run.
pub fn trace(root: &Path, name: &str) -> Vec<TraceEntry> {
    std::fs::read_to_string(state_dir(root, name).join("trace.jsonl"))
        .map(|raw| raw.lines().filter_map(|l| serde_json::from_str(l).ok()).collect())
        .unwrap_or_default()
}

/// The JSON an agent printed: its whole output, or the last line of a JSON stream.
fn agent_json(output: &str) -> Option<serde_json::Value> {
    serde_json::from_str(output.trim())
        .ok()
        .or_else(|| output.lines().rev().find_map(|l| serde_json::from_str(l.trim()).ok()))
}

/// Reads the lines an agent marked with [`BLOCKED_MARK`] and [`NOTE_MARK`]. The mark has to open
/// the line, so an agent that prints its prompt back reports nothing.
pub fn agent_report(output: &str) -> AgentReport {
    let json = agent_json(output);
    let text = json.as_ref().and_then(|value| value.get("result")?.as_str()).unwrap_or(output);
    let marked = |mark: &str| -> Vec<String> {
        text.lines()
            .filter_map(|line| {
                line.trim_start_matches([' ', '\t', '-', '*', '>']).strip_prefix(mark)
            })
            .map(|said| said.trim_matches([' ', '\t', '*', '\r']))
            .filter(|said| !said.is_empty())
            .map(|said| said.chars().take(MAX_NOTE_CHARS).collect())
            .take(MAX_NOTES)
            .collect()
    };
    AgentReport { blocked: marked(BLOCKED_MARK).into_iter().next(), notes: marked(NOTE_MARK) }
}

/// Cost and tokens an agent reported in its JSON output (Claude Code's `--output-format json`,
/// the last line of a JSON stream, or any object with `total_cost_usd` / `usage`).
pub fn agent_usage(output: &str) -> (Option<f64>, Option<u64>) {
    let Some(value) = agent_json(output) else {
        return (None, None);
    };
    let cost = value.get("total_cost_usd").and_then(serde_json::Value::as_f64);
    let tokens = value.get("usage").map(|usage| {
        ["input_tokens", "output_tokens", "cache_creation_input_tokens", "cache_read_input_tokens"]
            .iter()
            .filter_map(|k| usage.get(*k).and_then(serde_json::Value::as_u64))
            .sum()
    });
    (cost, tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specs_round_trip_with_defaults_and_names_are_checked() {
        let dir = tempfile::tempdir().expect("tmp");
        let raw = r#"{"goal":"g","agent":["claude","-p","{prompt}"],"done_when":"cargo test"}"#;
        std::fs::create_dir_all(dir.path().join(".harness/loops")).expect("dir");
        std::fs::write(spec_path(dir.path(), "fix"), raw).expect("write");
        let spec = load(dir.path(), "fix").expect("load");
        assert_eq!((spec.max_iterations, spec.max_minutes, spec.same_failure_limit), (5, 60, 3));
        assert_eq!(list(dir.path()), ["fix"]);
        assert!(validate_name("../x").is_err());
        assert_eq!(agent_preset("claude").expect("preset")[2], "{prompt}");
    }

    #[test]
    fn usage_is_read_from_claude_json_and_json_streams() {
        let json = r#"{"result":"ok","total_cost_usd":0.12,"usage":{"input_tokens":100,"output_tokens":20,"cache_read_input_tokens":5}}"#;
        assert_eq!(agent_usage(json), (Some(0.12), Some(125)));
        let stream = format!("{{\"type\":\"start\"}}\n{json}\n");
        assert_eq!(agent_usage(&stream), (Some(0.12), Some(125)));
        assert_eq!(agent_usage("plain text"), (None, None));
    }

    #[test]
    fn reports_are_read_from_the_closing_message_and_not_from_an_echoed_prompt() {
        let text = "Tried it.\n- **ANVIL-NOTE:** the port is taken\nANVIL-BLOCKED: no API key\n";
        let report = agent_report(text);
        assert_eq!(report.blocked.as_deref(), Some("no API key"));
        assert_eq!(report.notes, ["the port is taken"]);
        let json = serde_json::json!({ "result": text, "total_cost_usd": 0.1 }).to_string();
        assert_eq!(agent_report(&json), report);
        let echo = "Rules: end with a line that starts with `ANVIL-BLOCKED:` and the reason\nDone.";
        assert_eq!(agent_report(echo), AgentReport::default());
    }
}
