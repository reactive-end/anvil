//! The user's global memory: a fact saved from one repository (a tool installed on the machine)
//! reaches a session in another repository, through search, session start, and prompts.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};
use tempfile::TempDir;

fn anvil(root: &Path, home: &Path, args: &[&str], stdin: Option<&str>) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_anvil"))
        .args(args)
        .current_dir(root)
        .env("ANVIL_HOME", home)
        .env("NO_COLOR", "1")
        .env("ANVIL_NO_AUTO_DAEMON", "1")
        .env("ANVIL_LANG", "en")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn anvil");
    if let (Some(text), Some(mut pipe)) = (stdin, child.stdin.take()) {
        pipe.write_all(text.as_bytes()).expect("stdin");
    }
    child.wait_with_output().expect("wait")
}

fn ok(root: &Path, home: &Path, args: &[&str]) -> String {
    let out = anvil(root, home, args, None);
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(out.status.success(), "anvil {args:?}: {text}{}", String::from_utf8_lossy(&out.stderr));
    text
}

fn repo(home: &Path) -> TempDir {
    let dir = TempDir::new().expect("repo");
    for args in [
        ["init", "-q"].as_slice(),
        &["config", "user.email", "a@example.com"],
        &["config", "user.name", "A"],
    ] {
        Command::new("git").args(args).current_dir(dir.path()).output().expect("git");
    }
    std::fs::write(dir.path().join("README.md"), "# repo\n").expect("readme");
    ok(
        dir.path(),
        home,
        &["init", "--adapter", "claude", "--sonar", "no", "--architecture", "none"],
    );
    dir
}

fn hook_context(root: &Path, home: &Path, event: &str, fields: Value) -> String {
    let mut payload =
        json!({ "hook_event_name": event, "session_id": "s", "cwd": root.to_string_lossy() });
    if let (Some(obj), Value::Object(extra)) = (payload.as_object_mut(), fields) {
        obj.extend(extra);
    }
    let out =
        anvil(root, home, &["hook", event, "--adapter", "claude"], Some(&payload.to_string()));
    assert!(out.status.success(), "hook {event}: {}", String::from_utf8_lossy(&out.stderr));
    let value: Value = serde_json::from_slice(&out.stdout).expect("hook JSON");
    value.to_string()
}

#[test]
fn a_global_memory_saved_in_one_repository_reaches_another() {
    let home = TempDir::new().expect("home");
    let first = repo(home.path());
    let second = repo(home.path());
    ok(
        first.path(),
        home.path(),
        &[
            "mem",
            "save",
            "--global",
            "--kind",
            "domain",
            "--title",
            "MCP Toolbox for Databases is installed on this machine",
            "--what",
            "Google MCP Toolbox for Databases v1.18 is installed and on PATH as toolbox.",
            "--why",
            "Database tasks in any repository should use it instead of reinstalling it.",
            "--where",
            "toolbox on PATH",
            "--learned",
            "Check the global memory before installing machine-wide tools.",
            "--topic-key",
            "domain:mcp-toolbox-installed",
        ],
    );
    assert!(!first.path().join(".harness/memory/chunks").read_dir().is_ok_and(|mut d| d.any(
        |e| e.is_ok_and(|e| {
            std::fs::read_to_string(e.path()).is_ok_and(|t| t.contains("mcp-toolbox-installed"))
        })
    )));

    let search = ok(second.path(), home.path(), &["mem", "search", "toolbox databases"]);
    assert!(search.contains("[global]") && search.contains("MCP Toolbox"), "{search}");

    let start =
        hook_context(second.path(), home.path(), "SessionStart", json!({ "source": "startup" }));
    assert!(start.contains("domain:mcp-toolbox-installed"), "{start}");

    let got = ok(second.path(), home.path(), &["mem", "get", "domain:mcp-toolbox-installed"]);
    assert!(got.contains("\"scope\": \"global\""), "{got}");
}

#[test]
fn reading_never_creates_the_global_memory() {
    let home = TempDir::new().expect("home");
    let only = repo(home.path());
    ok(only.path(), home.path(), &["mem", "search", "anything"]);
    hook_context(only.path(), home.path(), "SessionStart", json!({ "source": "startup" }));
    assert!(!home.path().join("memory").exists(), "a read created ~/.anvil/memory");
}
