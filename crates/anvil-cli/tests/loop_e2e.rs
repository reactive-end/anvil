//! `anvil loop` end to end, with Anvil itself standing in for the agent: the loop stops once its
//! condition passes, halts when the check keeps failing the same way, and obeys its kill switch.

use std::path::Path;
use std::process::{Command, Output};

use serde_json::json;
use tempfile::TempDir;

fn anvil() -> &'static str {
    env!("CARGO_BIN_EXE_anvil")
}

fn repo() -> TempDir {
    let dir = TempDir::new().expect("repo");
    let git = Command::new("git").args(["init", "-q"]).current_dir(dir.path()).output();
    assert!(git.expect("git").status.success());
    let init = run(
        dir.path(),
        &["init", "--adapter", "claude", "--sonar", "no", "--architecture", "none"],
    );
    assert!(init.status.success(), "{}", String::from_utf8_lossy(&init.stderr));
    dir
}

fn run(root: &Path, args: &[&str]) -> Output {
    Command::new(anvil())
        .args(args)
        .current_dir(root)
        .env("ANVIL_NO_AUTO_DAEMON", "1")
        .env("NO_COLOR", "1")
        .output()
        .expect("anvil")
}

/// A loop whose "agent" is an anvil command and whose stop condition removes pin 1.
fn write_spec(root: &Path, name: &str, agent: &[&str], same_failure_limit: u32) {
    let mut argv = vec![anvil().to_owned()];
    argv.extend(agent.iter().map(|a| (*a).to_owned()));
    let spec = json!({
        "goal": "pin something",
        "agent": argv,
        "done_when": format!("\"{}\" pin remove 1", anvil()),
        "max_iterations": 4,
        "max_minutes": 5,
        "same_failure_limit": same_failure_limit,
    });
    std::fs::create_dir_all(root.join(".harness/loops")).expect("dir");
    std::fs::write(root.join(format!(".harness/loops/{name}.json")), spec.to_string())
        .expect("spec");
}

#[test]
fn a_loop_ends_once_its_stop_condition_passes() {
    let repo = repo();
    write_spec(repo.path(), "pin-it", &["pin", "add", "fixed"], 3);
    let out = run(repo.path(), &["loop", "run", "pin-it"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{text}{}", String::from_utf8_lossy(&out.stderr));
    assert!(text.contains("Result: done") && text.contains("Iterations: 1"), "{text}");
    let status = String::from_utf8_lossy(&run(repo.path(), &["loop", "status", "pin-it"]).stdout)
        .into_owned();
    assert!(status.contains("#1 agent_exit=0") && status.contains("check_exit=0"), "{status}");
    assert!(repo.path().join(".harness/.state/loops/pin-it/iteration-1.log").is_file());
}

#[test]
fn a_loop_that_keeps_failing_the_same_way_halts_with_exit_2() {
    let repo = repo();
    write_spec(repo.path(), "stuck", &["--version"], 2);
    let out = run(repo.path(), &["loop", "run", "stuck"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(2), "{text}");
    assert!(text.contains("Result: stuck") && text.contains("Iterations: 2"), "{text}");
    assert!(text.contains("Next:"), "{text}");
}

#[test]
fn a_blocked_agent_ends_the_loop_and_its_notes_reach_the_report() {
    let repo = repo();
    write_spec(repo.path(), "blocked", &[], 5);
    let path = repo.path().join(".harness/loops/blocked.json");
    let mut spec: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).expect("read")).expect("json");
    let said = "loop.say=ANVIL-NOTE: the port is taken\nANVIL-BLOCKED: no API key";
    spec["agent"] = json!(["git", "-c", said, "config", "--get", "loop.say"]);
    std::fs::write(&path, spec.to_string()).expect("write");
    let out = run(repo.path(), &["loop", "run", "blocked"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(2), "{text}");
    assert!(text.contains("Result: blocked (the agent is blocked: no API key)"), "{text}");
    assert!(text.contains("Iterations: 1") && text.contains("- the port is taken"), "{text}");
}

#[test]
fn the_kill_switch_stops_the_loop_before_its_next_iteration() {
    let repo = repo();
    write_spec(repo.path(), "halt", &["loop", "stop", "halt"], 5);
    let out = run(repo.path(), &["loop", "run", "halt"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(2), "{text}");
    assert!(text.contains("Result: stopped") && text.contains("Iterations: 1"), "{text}");
}
