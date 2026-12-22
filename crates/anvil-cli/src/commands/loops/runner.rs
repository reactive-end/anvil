//! One run of a loop: check, prompt the agent, check again, until done or a limit is reached.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anvil_core::circuit_breaker::{fingerprint, fingerprint_normalized, normalize_error};
use anvil_core::loops::{self, LoopEnd, LoopSpec, TraceEntry};
use anvil_core::proc_util::kill_process_tree;
use anyhow::{Context, Result};
use chrono::Utc;

use crate::commands::tasks::verify::run_verify_shell;

/// Lines of the failing check shown to the agent in the next prompt.
const FAILURE_TAIL_LINES: usize = 60;
/// Iterations in a row that may change nothing before the loop gives up.
const NO_PROGRESS_LIMIT: u32 = 2;
/// Agent runs in a row that may fail before the loop gives up.
const AGENT_FAILURE_LIMIT: u32 = 2;

/// How a run ended, with what it spent.
pub struct RunSummary {
    pub end: LoopEnd,
    pub iterations: u32,
    pub cost_usd: f64,
    pub tokens: u64,
    pub detail: String,
    /// Problems the agent reported along the way.
    pub notes: Vec<String>,
}

/// Outcome of the checks: the first one that failed, or the last one.
struct Check {
    code: i32,
    output: String,
    /// The verifier's exit code, when the stop condition passed and it ran.
    verifier: Option<i32>,
}

/// What the run has spent and learned so far, which decides when the loop gives up.
#[derive(Default)]
struct Limits {
    last_failure: Option<String>,
    same_failures: u32,
    unchanged: u32,
    agent_failures: u32,
    cost_usd: f64,
    tokens: u64,
    notes: Vec<String>,
}

/// Runs loop `name` from `spec` until it is done or halts.
pub fn run(root: &Path, name: &str, spec: &LoopSpec) -> Result<RunSummary> {
    let dir = loops::state_dir(root, name);
    fs::create_dir_all(&dir).with_context(|| format!("failed to create {}", dir.display()))?;
    let _ = fs::remove_file(loops::stop_file(root, name));
    let _ = fs::remove_file(dir.join("trace.jsonl"));
    let deadline = Instant::now() + Duration::from_secs(spec.max_minutes.saturating_mul(60));
    let mut limits = Limits::default();
    let mut check = run_checks(root, spec, deadline)?;
    if check.code == 0 {
        return Ok(summary(LoopEnd::Done, 0, &limits, "the goal was already met"));
    }
    for iteration in 1..=spec.max_iterations {
        if let Some(end) = halt_before(root, name, deadline) {
            return Ok(summary(end.0, iteration - 1, &limits, end.1));
        }
        let entry = iterate(root, name, spec, iteration, &check, deadline, &mut limits)?;
        check = entry.1;
        append_trace(&dir, &entry.0)?;
        if let Some((end, detail)) = judge(spec, &entry.0, &check, &mut limits) {
            return Ok(summary(end, iteration, &limits, &detail));
        }
    }
    Ok(summary(LoopEnd::Budget, spec.max_iterations, &limits, "out of iterations"))
}

fn summary(end: LoopEnd, iterations: u32, limits: &Limits, detail: &str) -> RunSummary {
    RunSummary {
        end,
        iterations,
        cost_usd: limits.cost_usd,
        tokens: limits.tokens,
        detail: detail.to_owned(),
        notes: limits.notes.clone(),
    }
}

/// The kill switch and the time budget, checked before each iteration.
fn halt_before(root: &Path, name: &str, deadline: Instant) -> Option<(LoopEnd, &'static str)> {
    if loops::stop_file(root, name).exists() {
        return Some((LoopEnd::Stopped, "stopped with `anvil loop stop`"));
    }
    (Instant::now() >= deadline).then_some((LoopEnd::Budget, "out of time"))
}

/// One iteration: prompt the agent, then run the checks again.
fn iterate(
    root: &Path,
    name: &str,
    spec: &LoopSpec,
    iteration: u32,
    previous: &Check,
    deadline: Instant,
    limits: &mut Limits,
) -> Result<(TraceEntry, Check)> {
    let started_at = Utc::now();
    let started = Instant::now();
    let before = tree_state(root);
    let left = deadline.saturating_duration_since(started);
    let prompt = build_prompt(name, spec, iteration, previous, &budget_left(spec, limits, left));
    let prompt = with_notes(prompt, &limits.notes);
    let log = loops::state_dir(root, name).join(format!("iteration-{iteration}.log"));
    let agent = run_agent(root, name, spec, &prompt, &log, deadline)?;
    let output = fs::read_to_string(&log).unwrap_or_default();
    let (cost, tokens) = loops::agent_usage(&output);
    limits.cost_usd += cost.unwrap_or(0.0);
    limits.tokens += tokens.unwrap_or(0);
    let report = loops::agent_report(&output);
    for note in &report.notes {
        if !limits.notes.contains(note) {
            limits.notes.push(note.clone());
        }
    }
    let agent_ok = agent == 0 && !output.trim().is_empty();
    limits.agent_failures = if agent_ok { 0 } else { limits.agent_failures + 1 };
    let changed = before.zip(tree_state(root)).map(|(a, b)| a != b);
    let check = run_checks(root, spec, deadline)?;
    let entry = TraceEntry {
        iteration,
        started_at,
        duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        agent_exit: agent,
        changed,
        cost_usd: cost,
        tokens,
        done_when_exit: if check.verifier.is_some() { 0 } else { check.code },
        verifier_exit: check.verifier,
        failure: if check.code == 0 { String::new() } else { failure_print(&check.output) },
        report,
    };
    Ok((entry, check))
}

/// Decides whether the loop ends after an iteration.
fn judge(
    spec: &LoopSpec,
    entry: &TraceEntry,
    check: &Check,
    limits: &mut Limits,
) -> Option<(LoopEnd, String)> {
    if check.code == 0 {
        return Some((LoopEnd::Done, "the stop condition and the verifier pass".to_owned()));
    }
    if let Some(reason) = &entry.report.blocked {
        return Some((LoopEnd::Blocked, format!("the agent is blocked: {reason}")));
    }
    if limits.agent_failures >= AGENT_FAILURE_LIMIT {
        return Some((
            LoopEnd::AgentFailed,
            "the agent failed twice in a row (see the iteration logs)".to_owned(),
        ));
    }
    let repeated = limits.last_failure.as_deref() == Some(entry.failure.as_str());
    limits.same_failures = if repeated { limits.same_failures + 1 } else { 1 };
    limits.last_failure = Some(entry.failure.clone());
    if limits.same_failures >= spec.same_failure_limit.max(2) {
        return Some((
            LoopEnd::Stuck,
            format!("the check failed the same way {} times", limits.same_failures),
        ));
    }
    limits.unchanged = if entry.changed == Some(false) { limits.unchanged + 1 } else { 0 };
    if limits.unchanged >= NO_PROGRESS_LIMIT {
        return Some((LoopEnd::NoProgress, "two iterations changed nothing".to_owned()));
    }
    over_budget(spec, limits)
}

fn over_budget(spec: &LoopSpec, limits: &Limits) -> Option<(LoopEnd, String)> {
    if let Some(max) = spec.max_cost_usd
        && limits.cost_usd >= max
    {
        return Some((LoopEnd::Budget, format!("spent ${:.2} of ${max:.2}", limits.cost_usd)));
    }
    if let Some(max) = spec.max_tokens
        && limits.tokens >= max
    {
        return Some((LoopEnd::Budget, format!("used {} of {max} tokens", limits.tokens)));
    }
    None
}

/// Runs the stop condition and, once it passes, the verifier; the first failure is the result.
fn run_checks(root: &Path, spec: &LoopSpec, deadline: Instant) -> Result<Check> {
    let done = run_shell(root, &spec.done_when, deadline)?;
    if done.code != 0 {
        return Ok(done);
    }
    match &spec.verifier {
        Some(verifier) => {
            let check = run_shell(root, verifier, deadline)?;
            Ok(Check { verifier: Some(check.code), ..check })
        }
        None => Ok(done),
    }
}

fn run_shell(root: &Path, command: &str, deadline: Instant) -> Result<Check> {
    let remaining = deadline.saturating_duration_since(Instant::now()).max(Duration::from_secs(30));
    let out = run_verify_shell(root, command, remaining)?;
    let mut output = String::from_utf8_lossy(&out.stdout).into_owned();
    output.push_str(&String::from_utf8_lossy(&out.stderr));
    Ok(Check { code: out.status_code, output, verifier: None })
}

fn failure_print(output: &str) -> String {
    fingerprint_normalized(&normalize_error(output))[..16].to_owned()
}

/// What is left of each budget the loop has, for the agent to size its next step.
fn budget_left(spec: &LoopSpec, limits: &Limits, time: Duration) -> String {
    let mut left = format!("{} of {} minutes", time.as_secs() / 60, spec.max_minutes);
    if let Some(max) = spec.max_cost_usd {
        left.push_str(&format!(", ${:.2} of ${max:.2}", (max - limits.cost_usd).max(0.0)));
    }
    if let Some(max) = spec.max_tokens {
        left.push_str(&format!(", {} of {max} tokens", max.saturating_sub(limits.tokens)));
    }
    left
}

/// Adds what earlier iterations reported: each one starts without the memory of the last.
fn with_notes(mut prompt: String, notes: &[String]) -> String {
    if !notes.is_empty() {
        prompt.push_str("\nEarlier iterations reported:\n- ");
        prompt.push_str(&notes.join("\n- "));
    }
    prompt
}

/// The prompt of one iteration: goal, stop condition, how it fails now, what is left to spend, and
/// the loop's rules.
fn build_prompt(name: &str, spec: &LoopSpec, iteration: u32, check: &Check, left: &str) -> String {
    let lines: Vec<&str> = check.output.lines().collect();
    let tail = lines[lines.len().saturating_sub(FAILURE_TAIL_LINES)..].join("\n");
    let verifier =
        spec.verifier.as_deref().map(|v| format!(" and then `{v}` passes")).unwrap_or_default();
    let fails = if check.verifier.is_some() { "The second one fails" } else { "It fails" };
    let mut prompt = format!(
        "You are working unattended in the Anvil loop `{name}`, iteration {iteration} of at most {}.\nGoal: {}\nThe loop ends when `{}` passes{verifier}. {fails} now; its last lines:\n```\n{tail}\n```\nLeft to spend on the whole loop: {left}.\nRules: make the smallest change that moves the check toward passing; never disable, skip or delete tests or checks to make it pass; do not commit or push.\nNobody is watching, so report in your closing message. When only a person can clear what stops you (a missing credential, a broken tool, a goal that contradicts the code), end with a line that opens with `{blocked}` and the reason: the loop stops there instead of spending the rest. When something else got in the way (a flaky test, a wrong instruction), add a line that opens with `{note}`; the next iteration and the person read it.",
        spec.max_iterations,
        spec.goal,
        spec.done_when,
        blocked = loops::BLOCKED_MARK,
        note = loops::NOTE_MARK,
    );
    if let Some(extra) = &spec.instructions {
        prompt.push('\n');
        prompt.push_str(extra);
    }
    prompt
}

/// Runs the agent with the prompt, its output in `log`; stops it at the deadline or when the
/// kill switch appears. Returns its exit code (124 when it was stopped).
fn run_agent(
    root: &Path,
    name: &str,
    spec: &LoopSpec,
    prompt: &str,
    log: &PathBuf,
    deadline: Instant,
) -> Result<i32> {
    let takes_arg = spec.agent.iter().any(|a| a.contains("{prompt}"));
    let args: Vec<String> = spec.agent.iter().map(|a| a.replace("{prompt}", prompt)).collect();
    let out =
        fs::File::create(log).with_context(|| format!("failed to create {}", log.display()))?;
    let err = out.try_clone()?;
    let mut child = match Command::new(&args[0])
        .args(&args[1..])
        .current_dir(root)
        .stdin(if takes_arg { Stdio::null() } else { Stdio::piped() })
        .stdout(Stdio::from(out))
        .stderr(Stdio::from(err))
        .spawn()
    {
        Ok(child) => child,
        Err(e) => {
            let _ = fs::write(log, format!("[anvil loop] could not start `{}`: {e}\n", args[0]));
            return Ok(127);
        }
    };
    if !takes_arg && let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(prompt.as_bytes());
    }
    let stop = loops::stop_file(root, name);
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status.code().unwrap_or(1));
        }
        if stop.exists() || Instant::now() >= deadline {
            kill_process_tree(&mut child);
            return Ok(124);
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// A fingerprint of the working tree (`git status` and `git diff`), or `None` outside git.
fn tree_state(root: &Path) -> Option<String> {
    let status = Command::new("git")
        .args(["status", "--porcelain=v1", "-uall"])
        .current_dir(root)
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    let diff = Command::new("git").args(["diff"]).current_dir(root).output().ok()?;
    let mut text = String::from_utf8_lossy(&status.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&diff.stdout));
    Some(fingerprint(&text))
}

fn append_trace(dir: &Path, entry: &TraceEntry) -> Result<()> {
    let mut file =
        fs::OpenOptions::new().create(true).append(true).open(dir.join("trace.jsonl"))?;
    writeln!(file, "{}", serde_json::to_string(entry)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_prompt_carries_what_is_left_and_what_earlier_iterations_reported() {
        let raw = r#"{"goal":"g","agent":["x"],"done_when":"test","verifier":"lint","max_cost_usd":2.0,"max_tokens":1000}"#;
        let spec: LoopSpec = serde_json::from_str(raw).expect("spec");
        let limits = Limits { cost_usd: 0.5, tokens: 1200, ..Limits::default() };
        let left = budget_left(&spec, &limits, Duration::from_secs(12 * 60 + 5));
        assert_eq!(left, "12 of 60 minutes, $1.50 of $2.00, 0 of 1000 tokens");
        let check = Check { code: 1, output: "boom".to_owned(), verifier: Some(1) };
        let prompt = build_prompt("fix", &spec, 2, &check, &left);
        assert!(prompt.contains(&left) && prompt.contains("The second one fails"), "{prompt}");
        assert_eq!(loops::agent_report(&prompt), loops::AgentReport::default());
        assert_eq!(with_notes("p".to_owned(), &[]), "p");
        let noted = with_notes(prompt, &["the port is taken".to_owned()]);
        assert!(noted.ends_with("Earlier iterations reported:\n- the port is taken"), "{noted}");
    }
}
