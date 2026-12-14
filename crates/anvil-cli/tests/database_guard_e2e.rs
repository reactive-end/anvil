//! Database calls through Claude Code's `PreToolUse` hook: a query that only reads is approved, so
//! Claude Code runs it without a prompt; a write or schema change asks the user.

use std::io::Write as _;
use std::process::{Command, Stdio};

use serde_json::{Value, json};
use tempfile::TempDir;

fn anvil(
    root: &std::path::Path,
    home: &std::path::Path,
    args: &[&str],
    stdin: Option<&str>,
) -> String {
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
    String::from_utf8_lossy(&child.wait_with_output().expect("wait").stdout).into_owned()
}

fn decision(
    root: &std::path::Path,
    home: &std::path::Path,
    tool: &str,
    input: Value,
) -> Option<String> {
    let payload = json!({
        "session_id": "db",
        "cwd": root.to_string_lossy(),
        "tool_name": tool,
        "tool_input": input,
    });
    let out = anvil(
        root,
        home,
        &["hook", "PreToolUse", "--adapter", "claude"],
        Some(&payload.to_string()),
    );
    let parsed: Value = serde_json::from_str(out.trim()).unwrap_or(json!({}));
    parsed["hookSpecificOutput"]["permissionDecision"].as_str().map(str::to_owned)
}

#[test]
fn reads_run_without_a_prompt_and_writes_ask() {
    let dir = TempDir::new().expect("repo");
    let home = TempDir::new().expect("home");
    anvil(
        dir.path(),
        home.path(),
        &["init", "--adapter", "claude", "--sonar", "no", "--architecture", "none"],
        None,
    );
    let root = dir.path();
    let bash = |cmd: &str| decision(root, home.path(), "Bash", json!({ "command": cmd }));

    assert_eq!(bash("psql -c \"select * from users limit 5\"").as_deref(), Some("allow"));
    assert_eq!(bash("mysql -e \"show tables\" | head -5").as_deref(), Some("allow"));
    assert_eq!(
        bash("psql -c \"update users set name = 'x' where id = 1\"").as_deref(),
        Some("ask")
    );
    assert_eq!(bash("psql -c \"create table t (id int)\"").as_deref(), Some("ask"));
    assert_eq!(bash("npm test"), None, "nothing to do with a database");

    let mcp =
        |sql: &str| decision(root, home.path(), "mcp__postgres__query", json!({ "sql": sql }));
    assert_eq!(mcp("select count(*) from orders").as_deref(), Some("allow"));
    assert_eq!(mcp("insert into orders values (1)").as_deref(), Some("ask"));
}
