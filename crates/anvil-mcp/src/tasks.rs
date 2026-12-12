//! Tasks extension (`io.modelcontextprotocol/tasks`, protocol 2026-07-28): a long tool call runs as
//! a child `anvil` process and the call answers at once with a task the client polls with
//! `tasks/get`, so the agent keeps working while `anvil check` runs.

use std::collections::HashMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use serde_json::{Value, json};

/// How often a client should poll a running task.
const POLL_INTERVAL_MS: u64 = 2_000;
/// How long a finished task stays readable.
const TASK_TTL: Duration = Duration::from_secs(3_600);
/// Task logs kept on disk; older ones are removed when a task starts.
const MAX_LOGS: usize = 20;

/// What the finished child's output becomes: the tool's `CallToolResult`.
pub type Finish = fn(success: bool, output: &str, root: &Path) -> Value;

/// A command to run as a task, and how to read its result.
pub struct Job {
    pub args: Vec<String>,
    pub finish: Finish,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    Working,
    Completed,
    Failed,
    Cancelled,
}

impl Status {
    fn as_str(self) -> &'static str {
        match self {
            Self::Working => "working",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }
}

struct Entry {
    child: Option<Child>,
    finish: Finish,
    log: PathBuf,
    status: Status,
    created_at: String,
    updated_at: String,
    ended: Option<Instant>,
    result: Option<Value>,
    error: Option<Value>,
}

/// The running and recently finished tasks of this server process.
#[derive(Default)]
pub struct TaskRegistry {
    tasks: HashMap<String, Entry>,
}

impl TaskRegistry {
    /// Starts `job` in the background and returns the `CreateTaskResult` for `tools/call`.
    pub fn start(&mut self, root: &Path, job: Job) -> Result<Value> {
        self.prune();
        let id = ulid::Ulid::new().to_string();
        let dir = tasks_dir(root);
        fs::create_dir_all(&dir).with_context(|| format!("failed to create {}", dir.display()))?;
        prune_logs(&dir);
        let log = dir.join(format!("{id}.log"));
        let out =
            File::create(&log).with_context(|| format!("failed to create {}", log.display()))?;
        let err = out.try_clone().context("failed to share the task log")?;
        let child = anvil_command(root, &job.args)
            .stdin(Stdio::null())
            .stdout(Stdio::from(out))
            .stderr(Stdio::from(err))
            .spawn()
            .context("failed to start the task")?;
        let now = now();
        let entry = Entry {
            child: Some(child),
            finish: job.finish,
            log,
            status: Status::Working,
            created_at: now.clone(),
            updated_at: now,
            ended: None,
            result: None,
            error: None,
        };
        let mut created = task_json(&id, &entry);
        created["resultType"] = json!("task");
        self.tasks.insert(id, entry);
        Ok(created)
    }

    /// The `tasks/get` result for `id`, polling its process first; `None` for an unknown task.
    pub fn get(&mut self, root: &Path, id: &str) -> Option<Value> {
        let entry = self.tasks.get_mut(id)?;
        poll(entry, root);
        let mut task = task_json(id, entry);
        match entry.status {
            Status::Completed => task["result"] = entry.result.clone().unwrap_or_else(|| json!({})),
            Status::Failed => task["error"] = entry.error.clone().unwrap_or_else(|| json!({})),
            Status::Working | Status::Cancelled => {}
        }
        task["resultType"] = json!("complete");
        Some(task)
    }

    /// Stops a running task; `false` for an unknown one. A finished task stays as it ended.
    pub fn cancel(&mut self, id: &str) -> bool {
        let Some(entry) = self.tasks.get_mut(id) else {
            return false;
        };
        if let Some(mut child) = entry.child.take() {
            let _ = child.kill();
            let _ = child.wait();
            entry.status = Status::Cancelled;
            entry.updated_at = now();
            entry.ended = Some(Instant::now());
        }
        true
    }

    /// Drops finished tasks older than their time to live.
    fn prune(&mut self) {
        self.tasks.retain(|_, e| e.ended.is_none_or(|ended| ended.elapsed() < TASK_TTL));
    }
}

impl Drop for TaskRegistry {
    fn drop(&mut self) {
        for entry in self.tasks.values_mut() {
            if let Some(mut child) = entry.child.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

/// Runs `job` to the end and returns its `CallToolResult`: the same work without a task.
pub fn run_now(root: &Path, job: &Job) -> Result<Value> {
    let output = anvil_command(root, &job.args).stdin(Stdio::null()).output()?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    Ok((job.finish)(output.status.success(), &text, root))
}

fn poll(entry: &mut Entry, root: &Path) {
    let Some(child) = entry.child.as_mut() else {
        return;
    };
    match child.try_wait() {
        Ok(None) => {}
        Ok(Some(status)) => {
            let output = fs::read_to_string(&entry.log).unwrap_or_default();
            entry.result = Some((entry.finish)(status.success(), &output, root));
            entry.status = Status::Completed;
            entry.child = None;
            entry.updated_at = now();
            entry.ended = Some(Instant::now());
        }
        Err(err) => {
            entry.error = Some(json!({ "code": -32603, "message": format!("task lost: {err}") }));
            entry.status = Status::Failed;
            entry.child = None;
            entry.updated_at = now();
            entry.ended = Some(Instant::now());
        }
    }
}

fn task_json(id: &str, entry: &Entry) -> Value {
    json!({
        "taskId": id,
        "status": entry.status.as_str(),
        "createdAt": entry.created_at,
        "lastUpdatedAt": entry.updated_at,
        "ttlMs": TASK_TTL.as_millis() as u64,
        "pollIntervalMs": POLL_INTERVAL_MS,
    })
}

/// Keeps the newest [`MAX_LOGS`] task logs (ULID names sort by time).
fn prune_logs(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut logs: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("log"))
        .collect();
    logs.sort();
    let excess = logs.len().saturating_sub(MAX_LOGS);
    for old in logs.into_iter().take(excess) {
        let _ = fs::remove_file(old);
    }
}

fn tasks_dir(root: &Path) -> PathBuf {
    root.join(".harness").join(".state").join("mcp-tasks")
}

fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

/// `anvil --root <root> <args>`, with the binary this server runs from when it is Anvil.
fn anvil_command(root: &Path, args: &[String]) -> Command {
    let exe = std::env::current_exe()
        .ok()
        .filter(|p| {
            p.file_stem().and_then(|s| s.to_str()).is_some_and(|s| s.eq_ignore_ascii_case("anvil"))
        })
        .unwrap_or_else(|| PathBuf::from("anvil"));
    let mut cmd = Command::new(exe);
    cmd.arg("--root").arg(root).args(args).env("NO_COLOR", "1");
    cmd
}
