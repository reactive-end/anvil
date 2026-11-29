//! `anvil agy run` and `anvil agy result`: one brief to an Antigravity model in this repository,
//! in the foreground or detached, and a report of what it changed against the brief's `SCOPE:`.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anvil_core::config::orchestrator::{EffortLevel, agy_model, is_agy_model_id};
use anvil_core::fs_util::atomic_write;
use anvil_core::orchestrator_mode::{parse_scope, scope_allows};
use anvil_core::proc_util::run_command_with_timeout;
use anvil_hooks::roles::AGY_SCOPE_ENV;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::changes::{changed_between, snapshot};
use super::hooks;
use super::models::available_models;
use crate::commands::ExitCodeError;

const MODES: &[&str] = &["auto", "accept-edits", "plan"];
/// Windows caps a command line near 32k characters; the brief travels as one argument.
const MAX_BRIEF_CHARS: usize = 30_000;
const JOBS_DIR: &str = ".harness/.state/agy";

const PREAMBLE: &str = "You are an executor working in this repository. Carry out the brief below exactly.
- Edit only files inside its `SCOPE:`; other agents may be editing the rest of the repository.
- Fix root causes. Never skip, delete, or weaken tests, and never suppress diagnostics.
- Before finishing, run the done command from the brief (normally `anvil check --scope <paths>`).
- Do not commit, push, create branches, or start other agents.
End with at most 15 lines: files changed and why, the verification commands with their results, and anything unfinished.

BRIEF:
";

pub struct RunArgs {
    pub model: String,
    pub effort: Option<String>,
    pub brief: Option<String>,
    pub conversation: Option<String>,
    pub mode: String,
    pub timeout: u64,
    pub detach: bool,
    pub json: bool,
    pub job: Option<String>,
}

/// What one run did, printed and stored for detached jobs.
#[derive(Debug, Serialize, Deserialize)]
struct RunReport {
    model: String,
    status: String,
    conversation_id: Option<String>,
    response: String,
    scope: Vec<String>,
    /// `active`, or `inactive: <why>` when Anvil's hooks will not run inside the agy session.
    #[serde(default)]
    hooks: String,
    files_changed: Vec<String>,
    out_of_scope: Vec<String>,
    duration_seconds: Option<f64>,
    total_tokens: Option<u64>,
}

impl RunReport {
    fn failed(&self) -> bool {
        self.status != "SUCCESS" || !self.out_of_scope.is_empty()
    }
}

/// `anvil agy run`.
pub fn execute(root: &Path, args: &RunArgs) -> Result<()> {
    let model = with_effort(model_id(&args.model)?, args.effort.as_deref())?;
    if !MODES.contains(&args.mode.as_str()) {
        bail!("unsupported mode `{}` (use {})", args.mode, MODES.join(", "));
    }
    let brief = read_brief(root, args)?;
    // A follow-up keeps the scope of the conversation it continues unless it states a new one.
    let scope = match (parse_scope(&brief), &args.conversation) {
        (Ok(scope), _) => scope,
        (Err(_), Some(id)) => conversation_scope(root, id),
        (Err(err), None) => bail!("the brief needs a `SCOPE: path, path` line: {err}"),
    };
    if args.detach {
        return detach(root, args, &brief);
    }
    let report = run_agy(root, &model, args, &brief, scope);
    if let Some(job) = &args.job {
        atomic_write(&job_path(root, job, "json"), &serde_json::to_vec_pretty(&report)?)?;
    }
    if let Some(id) = &report.conversation_id {
        remember_scope(root, id, &report.scope);
    }
    print_report(&report, args.json)?;
    if report.failed() {
        return Err(ExitCodeError::silent(1).into());
    }
    Ok(())
}

/// `anvil agy result <job> [--wait SECS]`.
pub fn result(root: &Path, job: &str, wait: u64, json: bool) -> Result<()> {
    check_job_id(job)?;
    let path = job_path(root, job, "json");
    let deadline = Instant::now() + Duration::from_secs(wait);
    while !path.is_file() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_secs(2));
    }
    let Ok(text) = fs::read_to_string(&path) else {
        if !job_path(root, job, "brief").is_file() {
            bail!("no agy job `{job}` in {JOBS_DIR}");
        }
        println!("agy job {job} is still running; run `anvil agy result {job} --wait 540` again");
        return Err(ExitCodeError::silent(2).into());
    };
    let report: RunReport = serde_json::from_str(&text).context("unreadable agy job result")?;
    print_report(&report, json)?;
    if report.failed() {
        return Err(ExitCodeError::silent(1).into());
    }
    Ok(())
}

fn model_id(raw: &str) -> Result<String> {
    let raw = raw.trim();
    match agy_model(raw) {
        Some(id) => Ok(id.to_owned()),
        None if is_agy_model_id(raw) => Ok(raw.to_owned()),
        None => bail!("`{raw}` is not an agy model id (see `anvil agy models`)"),
    }
}

/// The model to run: `<id>-<effort>` when `agy` lists it, else `id` as given (a full id, or a
/// family without that effort).
fn with_effort(model: String, effort: Option<&str>) -> Result<String> {
    let Some(raw) = effort else { return Ok(model) };
    let level = EffortLevel::parse(raw)?;
    let available: Vec<String> = available_models().into_iter().map(|m| m.id).collect();
    Ok(resolve_effort(&model, level, &available))
}

fn resolve_effort(model: &str, effort: EffortLevel, available: &[String]) -> String {
    let variant = format!("{model}-{}", effort.as_str());
    if available.contains(&variant) { variant } else { model.to_owned() }
}

/// The brief: `--brief`, the detached job's file, or standard input.
fn read_brief(root: &Path, args: &RunArgs) -> Result<String> {
    let brief = match (&args.brief, &args.job) {
        (Some(text), _) => text.clone(),
        (None, Some(job)) => fs::read_to_string(job_path(root, job, "brief"))
            .with_context(|| format!("missing brief of agy job `{job}`"))?,
        (None, None) => {
            let mut text = String::new();
            std::io::stdin().read_to_string(&mut text).context("failed to read the brief")?;
            text
        }
    };
    let brief = brief.trim().to_owned();
    if brief.is_empty() {
        bail!("empty brief: pass it on standard input or with --brief");
    }
    if brief.chars().count() > MAX_BRIEF_CHARS {
        bail!(
            "the brief is over {MAX_BRIEF_CHARS} characters; point to files instead of pasting them"
        );
    }
    Ok(brief)
}

fn run_agy(root: &Path, model: &str, args: &RunArgs, brief: &str, scope: Vec<String>) -> RunReport {
    let prompt =
        if args.conversation.is_some() { brief.to_owned() } else { format!("{PREAMBLE}{brief}") };
    let mut command = Command::new("agy");
    command
        .arg("--print")
        .arg(&prompt)
        .args(["--model", model, "--output-format", "json", "--mode", &args.mode])
        .arg("--print-timeout")
        .arg(format!("{}s", args.timeout))
        .current_dir(root);
    if !scope.is_empty() {
        command.env(AGY_SCOPE_ENV, scope.join("\n"));
    }
    if let Some(id) = &args.conversation {
        command.args(["--conversation", id]);
    }
    let hooks = hooks::status(root);
    let before = snapshot(root);
    let outcome = run_command_with_timeout(&mut command, Duration::from_secs(args.timeout + 30));
    let files_changed = changed_between(&before, &snapshot(root));
    let out_of_scope = if scope.is_empty() {
        Vec::new()
    } else {
        files_changed.iter().filter(|f| !scope_allows(&scope, f)).cloned().collect()
    };
    let parsed = match outcome {
        Ok(out) if out.timed_out => Err(format!("timed out after {}s", args.timeout)),
        Ok(out) => serde_json::from_slice::<Value>(&out.stdout)
            .map_err(|_| tail(&String::from_utf8_lossy(&out.stderr))),
        Err(err) => Err(format!("could not start `agy`: {err:#}")),
    };
    report(model, parsed, Outcome { scope, hooks, files_changed, out_of_scope })
}

/// What the run touched, next to what agy answered.
struct Outcome {
    scope: Vec<String>,
    hooks: String,
    files_changed: Vec<String>,
    out_of_scope: Vec<String>,
}

fn report(model: &str, parsed: Result<Value, String>, outcome: Outcome) -> RunReport {
    let Outcome { scope, hooks, files_changed, out_of_scope } = outcome;
    let (status, value) = match parsed {
        Ok(v) => (v["status"].as_str().unwrap_or("UNKNOWN").to_owned(), v),
        Err(message) => ("ERROR".to_owned(), serde_json::json!({ "response": message })),
    };
    RunReport {
        model: model.to_owned(),
        status,
        conversation_id: value["conversation_id"].as_str().map(str::to_owned),
        response: value["response"].as_str().unwrap_or_default().trim().to_owned(),
        scope,
        hooks,
        files_changed,
        out_of_scope,
        duration_seconds: value["duration_seconds"].as_f64(),
        total_tokens: value["usage"]["total_tokens"].as_u64(),
    }
}

fn tail(text: &str) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let start = lines.len().saturating_sub(5);
    let joined = lines[start..].join(" | ");
    if joined.is_empty() { "agy printed no result".to_owned() } else { joined }
}

fn print_report(report: &RunReport, json: bool) -> Result<()> {
    if json {
        println!("{}", serde_json::to_string_pretty(report)?);
        return Ok(());
    }
    let conversation = report.conversation_id.as_deref().unwrap_or("none");
    println!("agy {} · {} · conversation {conversation}", report.model, report.status);
    if !report.response.is_empty() {
        println!("{}", report.response);
    }
    let changed = if report.files_changed.is_empty() {
        "none".to_owned()
    } else {
        report.files_changed.join(", ")
    };
    if !report.hooks.is_empty() {
        println!("hooks: {}", report.hooks);
    }
    println!("files changed: {changed}");
    if !report.out_of_scope.is_empty() {
        println!(
            "OUTSIDE SCOPE ({}): {} (review or revert them)",
            report.scope.join(", "),
            report.out_of_scope.join(", ")
        );
    }
    if let (Some(secs), Some(tokens)) = (report.duration_seconds, report.total_tokens) {
        println!("{tokens} tokens · {secs:.0}s");
    }
    Ok(())
}

/// Starts this command again in the background with the brief in a job file, and prints the job.
fn detach(root: &Path, args: &RunArgs, brief: &str) -> Result<()> {
    let job = ulid::Ulid::new().to_string();
    let brief_path = job_path(root, &job, "brief");
    if let Some(parent) = brief_path.parent() {
        fs::create_dir_all(parent)?;
    }
    atomic_write(&brief_path, brief.as_bytes())?;
    let exe = std::env::current_exe().context("cannot locate the anvil binary")?;
    let mut command = Command::new(exe);
    command
        .arg("--root")
        .arg(root)
        .args(["agy", "run", "--model", &args.model, "--mode", &args.mode])
        .args(["--timeout", &args.timeout.to_string(), "--job", &job])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(id) = &args.conversation {
        command.args(["--conversation", id]);
    }
    if let Some(effort) = &args.effort {
        command.args(["--effort", effort]);
    }
    detach_from_console(&mut command);
    command.spawn().context("failed to start the detached agy run")?;
    println!("agy job {job} started; read it with `anvil agy result {job} --wait 540`");
    Ok(())
}

#[cfg(windows)]
fn detach_from_console(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
}

#[cfg(not(windows))]
fn detach_from_console(_command: &mut Command) {}

/// Conversation id to the `SCOPE:` its first brief granted.
type Scopes = std::collections::BTreeMap<String, Vec<String>>;

fn scopes_path(root: &Path) -> PathBuf {
    root.join(JOBS_DIR).join("scopes.json")
}

fn conversation_scope(root: &Path, id: &str) -> Vec<String> {
    let scopes: Scopes = fs::read_to_string(scopes_path(root))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    scopes.get(id).cloned().unwrap_or_default()
}

fn remember_scope(root: &Path, id: &str, scope: &[String]) {
    if scope.is_empty() {
        return;
    }
    let path = scopes_path(root);
    let mut scopes: Scopes = fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    scopes.insert(id.to_owned(), scope.to_vec());
    if let (Some(parent), Ok(bytes)) = (path.parent(), serde_json::to_vec_pretty(&scopes)) {
        let _ = fs::create_dir_all(parent);
        let _ = atomic_write(&path, &bytes);
    }
}

fn check_job_id(job: &str) -> Result<()> {
    if job.is_empty() || !job.chars().all(|c| c.is_ascii_alphanumeric()) {
        bail!("`{job}` is not an agy job id");
    }
    Ok(())
}

fn job_path(root: &Path, job: &str, ext: &str) -> PathBuf {
    root.join(JOBS_DIR).join(format!("{job}.{ext}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agy_results_become_reports_and_failures_are_flagged() {
        let ok = serde_json::json!({
            "conversation_id": "c-1", "status": "SUCCESS", "response": "done\n",
            "duration_seconds": 12.5, "usage": { "total_tokens": 900 }
        });
        let done = report("gemini-4-neon-high", Ok(ok), outcome(&["src"], &["src/a.rs"], &[]));
        assert_eq!(done.conversation_id.as_deref(), Some("c-1"));
        assert_eq!((done.response.as_str(), done.total_tokens), ("done", Some(900)));
        assert!(!done.failed());
        let strayed = report_with_stray();
        assert!(strayed.failed(), "a file outside SCOPE fails the run");
        let broken = report("m", Err("boom".into()), outcome(&[], &[], &[]));
        assert_eq!((broken.status.as_str(), broken.response.as_str()), ("ERROR", "boom"));
        assert!(broken.failed());
    }

    fn report_with_stray() -> RunReport {
        let ok = serde_json::json!({ "status": "SUCCESS" });
        report("m", Ok(ok), outcome(&["src"], &["README.md"], &["README.md"]))
    }

    fn outcome(scope: &[&str], changed: &[&str], stray: &[&str]) -> Outcome {
        let owned = |items: &[&str]| items.iter().map(|s| (*s).to_owned()).collect();
        Outcome {
            scope: owned(scope),
            hooks: "active".to_owned(),
            files_changed: owned(changed),
            out_of_scope: owned(stray),
        }
    }

    #[test]
    fn a_follow_up_keeps_the_scope_of_its_conversation() {
        let dir = tempfile::tempdir().expect("tmp");
        assert!(conversation_scope(dir.path(), "c-1").is_empty());
        remember_scope(dir.path(), "c-1", &["notes/hello.txt".to_owned()]);
        remember_scope(dir.path(), "c-2", &[]);
        assert_eq!(conversation_scope(dir.path(), "c-1"), ["notes/hello.txt"]);
        assert!(conversation_scope(dir.path(), "c-2").is_empty());
    }

    #[test]
    fn an_effort_picks_the_listed_variant_of_a_family() {
        let available: Vec<String> =
            ["gemini-4-neon-low", "gemini-4-neon-high", "gemini-pro-orchestrator"]
                .map(str::to_owned)
                .to_vec();
        let pick = |model: &str, effort| resolve_effort(model, effort, &available);
        assert_eq!(pick("gemini-4-neon", EffortLevel::High), "gemini-4-neon-high");
        assert_eq!(pick("gemini-4-neon", EffortLevel::Max), "gemini-4-neon", "not offered");
        assert_eq!(pick("gemini-4-neon-high", EffortLevel::Low), "gemini-4-neon-high");
        assert_eq!(pick("gemini-pro-orchestrator", EffortLevel::High), "gemini-pro-orchestrator");
        assert_eq!(with_effort("m".to_owned(), None).unwrap(), "m");
        assert!(with_effort("m".to_owned(), Some("turbo")).is_err());
    }

    #[test]
    fn model_ids_and_job_ids_are_checked() {
        assert_eq!(model_id("agy:gemini-4-neon-high").unwrap(), "gemini-4-neon-high");
        assert_eq!(model_id("gemini-3.8-flash-low").unwrap(), "gemini-3.8-flash-low");
        assert!(model_id("agy:x y").is_err() && model_id("").is_err());
        assert!(check_job_id("01J00000000000000000000000").is_ok());
        assert!(check_job_id("../etc").is_err() && check_job_id("").is_err());
    }
}
