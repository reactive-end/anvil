use std::process::Command;
use std::time::{Duration, Instant};

use anyhow::Result;

use anvil_core::compressor::compress_output;
use anvil_core::proc_util::run_command_with_timeout;

#[test]
fn run_command_with_timeout_passes_fast_command() -> Result<()> {
    #[cfg(windows)]
    let mut cmd = {
        let mut c = Command::new("cmd");
        c.args(["/C", "echo hello-anvil"]);
        c
    };
    #[cfg(not(windows))]
    let mut cmd = {
        let mut c = Command::new("sh");
        c.args(["-c", "echo hello-anvil"]);
        c
    };

    let out = run_command_with_timeout(&mut cmd, Duration::from_secs(5))?;
    assert!(!out.timed_out);
    assert_eq!(out.status_code, 0);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("hello-anvil"));
    Ok(())
}

#[test]
fn run_command_with_timeout_kills_slow_command() -> Result<()> {
    #[cfg(windows)]
    let mut cmd = {
        let mut c = Command::new("ping");
        c.args(["-n", "10", "127.0.0.1"]);
        c
    };
    #[cfg(not(windows))]
    let mut cmd = {
        let mut c = Command::new("sleep");
        c.args(["10"]);
        c
    };

    let out = run_command_with_timeout(&mut cmd, Duration::from_millis(150))?;
    assert!(out.timed_out);
    assert_eq!(out.status_code, 124);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("[anvil] process timed out after 150ms"));
    Ok(())
}

#[test]
fn timeout_kills_grandchildren_and_keeps_partial_output() -> Result<()> {
    // The shell has to print before the timeout fires: 600 ms was not enough on a busy macOS
    // runner. The bound below stays far under the 20 s the grandchild lives, so waiting for it
    // instead of timing out still fails.
    let timeout = Duration::from_secs(3);
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.args(["/C", "echo partial-line&& ping -n 20 127.0.0.1"]);
        c
    } else {
        let mut c = Command::new("sh");
        c.args(["-c", "echo partial-line; sleep 20; echo unreachable"]);
        c
    };

    let started = Instant::now();
    let out = run_command_with_timeout(&mut cmd, timeout)?;
    assert!(out.timed_out);
    assert!(
        started.elapsed() < Duration::from_secs(12),
        "a grandchild holding the pipes must not delay the timeout: {:?}",
        started.elapsed()
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("partial-line"), "output before the timeout is kept: {stdout:?}");
    assert!(!stdout.contains("unreachable"), "the shell ran on after its child died: {stdout:?}");
    Ok(())
}

#[test]
fn compressed_output_names_timeouts_explicitly() -> Result<()> {
    let raw = "test a ... ok

[anvil] process timed out after 300000ms
";
    let out = compress_output(None, "cargo test", 124, raw, 50, 1200)?;
    assert!(!out.passed);
    assert!(out.summary.starts_with("TIMEOUT: killed after 300000ms"), "{}", out.summary);
    assert!(out.lines[0].contains("tier1_timeout_secs"));

    let ordinary = compress_output(None, "cargo test", 1, raw, 50, 1200)?;
    assert!(!ordinary.summary.contains("TIMEOUT"));
    Ok(())
}

/// Gradle's wrapper exits while the daemon it started keeps the inherited stdout/stderr open; the
/// run must return once the command itself exits instead of waiting for that pipe to close.
#[test]
fn a_command_that_leaves_a_child_holding_its_output_returns_when_it_exits() {
    #[cfg(windows)]
    let mut cmd = {
        let mut c = Command::new("cmd");
        c.args(["/C", "start /B ping -n 20 127.0.0.1 >nul & echo launched"]);
        c
    };
    #[cfg(not(windows))]
    let mut cmd = {
        let mut c = Command::new("sh");
        c.args(["-c", "sleep 20 & echo launched"]);
        c
    };
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(run_command_with_timeout(&mut cmd, Duration::from_secs(60)));
    });
    let out = rx
        .recv_timeout(Duration::from_secs(12))
        .expect("waited on the grandchild's pipe instead of the command")
        .expect("runs");
    assert!(!out.timed_out);
    assert_eq!(out.status_code, 0);
    assert!(String::from_utf8_lossy(&out.stdout).contains("launched"));
}
