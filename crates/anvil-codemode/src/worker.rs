//! Runs Code Mode scripts in a child process: Boa can neither interrupt one long native call (a
//! huge `Array.from`) nor bound its heap, so in-process a script could keep the long-lived MCP
//! server busy or exhaust its memory. A worker can be killed at the deadline, and on Unix it caps
//! its own address space (`RLIMIT_AS`); a worker that runs out of memory dies alone.
//!
//! The host spawns `<program> __codemode-worker` and sends one request line; the worker sends a
//! `call` line per tool call (the host answers each with the tool's result) and a final `done`
//! line. Every line is JSON.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{CodeModePolicy, CodeModeResult, ToolDispatcher};

/// First argument that turns the host binary into a Code Mode worker (see [`worker_main`]).
pub const WORKER_ARG: &str = "__codemode-worker";

/// Time the host allows past the script's own deadline (process start, final line) before it
/// kills the worker.
const KILL_GRACE: Duration = Duration::from_millis(750);

/// Most worker stderr kept for the error report.
const MAX_STDERR_BYTES: u64 = 16 * 1024;

static WORKER_PROGRAM: OnceLock<PathBuf> = OnceLock::new();

/// Makes every later [`crate::execute_script`] in this process run its script in a child process
/// of `program`, which must call [`worker_main`] when its first argument is [`WORKER_ARG`].
pub fn use_worker_process(program: PathBuf) {
    // A second registration names the same binary; the first one stays.
    let _ = WORKER_PROGRAM.set(program);
}

pub(crate) fn worker_program() -> Option<&'static Path> {
    WORKER_PROGRAM.get().map(PathBuf::as_path)
}

#[derive(Serialize, Deserialize)]
struct WorkerRequest {
    script: String,
    tools: Vec<String>,
    policy: CodeModePolicy,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum WorkerMessage {
    Call { tool: String, args: Value },
    Done { outcome: Result<CodeModeResult, String> },
}

/// Worker side: reads the request from stdin, runs it in this process under its memory cap, and
/// reports on stdout. Returns the process exit code; returning ends a VM thread still stuck in a
/// native call.
pub fn worker_main() -> u8 {
    let mut input = BufReader::new(std::io::stdin());
    let mut line = String::new();
    let request = match input.read_line(&mut line) {
        Ok(_) => serde_json::from_str::<WorkerRequest>(&line).ok(),
        Err(_) => None,
    };
    let Some(request) = request else {
        eprintln!("Code Mode worker: unreadable request");
        return 2;
    };
    if let Err(err) = crate::limits::cap_own_memory(request.policy.max_memory_mb) {
        eprintln!("Code Mode worker: memory cap not applied: {err:#}");
    }
    let tools: Vec<&str> = request.tools.iter().map(String::as_str).collect();
    let mut dispatcher = StdioDispatcher { input };
    let outcome =
        crate::execute_in_process(&request.script, &tools, &mut dispatcher, &request.policy)
            .map_err(|err| format!("{err:#}"));
    match send(&WorkerMessage::Done { outcome }) {
        Ok(()) => 0,
        Err(_) => 2,
    }
}

/// Forwards the script's tool calls to the host over stdio.
struct StdioDispatcher<R> {
    input: R,
}

impl<R: BufRead> ToolDispatcher for StdioDispatcher<R> {
    fn call(&mut self, name: &str, args: Value) -> Result<Value> {
        send(&WorkerMessage::Call { tool: name.to_owned(), args })?;
        let mut line = String::new();
        if self.input.read_line(&mut line)? == 0 {
            bail!("Code Mode host closed the channel");
        }
        serde_json::from_str::<Result<Value, String>>(&line)?.map_err(|msg| anyhow!(msg))
    }
}

fn send(message: &WorkerMessage) -> Result<()> {
    let mut out = std::io::stdout().lock();
    serde_json::to_writer(&mut out, message)?;
    out.write_all(b"\n")?;
    out.flush()?;
    Ok(())
}

/// How the host's wait for the worker ended.
enum Ended {
    Done(Result<CodeModeResult, String>),
    TimedOut,
    Exited,
}

/// Host side: runs `script` in a worker of `program`, serving its tool calls with `dispatcher`.
pub(crate) fn execute_in_worker(
    program: &Path,
    script: &str,
    allowed_tools: &[&str],
    dispatcher: &mut dyn ToolDispatcher,
    policy: &CodeModePolicy,
) -> Result<CodeModeResult> {
    let mut child = Command::new(program)
        .arg(WORKER_ARG)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("failed to start the Code Mode worker {}", program.display()))?;
    let (Some(mut stdin), Some(stdout), Some(stderr)) =
        (child.stdin.take(), child.stdout.take(), child.stderr.take())
    else {
        let _ = child.kill();
        bail!("Code Mode worker started without its pipes");
    };
    let lines = spawn_line_reader(stdout);
    let stderr_text = thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.take(MAX_STDERR_BYTES).read_to_string(&mut text);
        text
    });

    let request = WorkerRequest {
        script: script.to_owned(),
        tools: allowed_tools.iter().map(|t| (*t).to_owned()).collect(),
        policy: policy.clone(),
    };
    let deadline = Instant::now() + Duration::from_millis(policy.timeout_ms.max(1)) + KILL_GRACE;
    let ended = match write_line(&mut stdin, &request) {
        Ok(()) => serve_worker(&lines, &mut stdin, dispatcher, deadline),
        Err(_) => Ended::Exited,
    };
    drop(stdin);
    // Done or not, the worker has nothing left to do: stop it before reaping it.
    let _ = child.kill();
    let status = child.wait().context("failed to wait for the Code Mode worker")?;
    match ended {
        Ended::Done(Ok(result)) => Ok(result),
        Ended::Done(Err(message)) => Err(anyhow!(message)),
        Ended::TimedOut => bail!("Code Mode execution timed out after {} ms", policy.timeout_ms),
        Ended::Exited => {
            let stderr = stderr_text.join().unwrap_or_default();
            if stderr.contains("memory allocation of") {
                bail!(
                    "Code Mode script ran out of memory (cap {} MiB) and was stopped",
                    policy.max_memory_mb
                );
            }
            bail!("Code Mode worker exited unexpectedly ({status}): {}", stderr.trim())
        }
    }
}

fn spawn_line_reader(stdout: impl Read + Send + 'static) -> Receiver<String> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    rx
}

fn serve_worker(
    lines: &Receiver<String>,
    stdin: &mut ChildStdin,
    dispatcher: &mut dyn ToolDispatcher,
    deadline: Instant,
) -> Ended {
    loop {
        let line = match lines.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(line) => line,
            Err(RecvTimeoutError::Timeout) => return Ended::TimedOut,
            Err(RecvTimeoutError::Disconnected) => return Ended::Exited,
        };
        match serde_json::from_str::<WorkerMessage>(&line) {
            Ok(WorkerMessage::Call { tool, args }) => {
                let reply = dispatcher.call(&tool, args).map_err(|err| format!("{err:#}"));
                if write_line(stdin, &reply).is_err() {
                    return Ended::Exited;
                }
            }
            Ok(WorkerMessage::Done { outcome }) => return Ended::Done(outcome),
            Err(err) => return Ended::Done(Err(format!("Code Mode worker sent `{line}`: {err}"))),
        }
    }
}

fn write_line(stdin: &mut ChildStdin, value: &impl Serialize) -> Result<()> {
    serde_json::to_writer(&mut *stdin, value)?;
    stdin.write_all(b"\n")?;
    stdin.flush()?;
    Ok(())
}
