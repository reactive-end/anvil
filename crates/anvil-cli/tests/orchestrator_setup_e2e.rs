//! `anvil orchestrator setup` in the repositories people actually have: one wired for Antigravity
//! only (Claude Code then had no Anvil hooks or MCP server, so nothing enforced the roles) and one
//! wired for Claude Code only with an Antigravity (`agy:`) executor (its hooks were missing).

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::TempDir;

fn anvil(root: &Path, home: &Path, args: &[&str]) -> String {
    let out: Output = Command::new(env!("CARGO_BIN_EXE_anvil"))
        .args(args)
        .current_dir(root)
        .env("ANVIL_HOME", home)
        .env("NO_COLOR", "1")
        .env("ANVIL_NO_AUTO_DAEMON", "1")
        .env("ANVIL_LANG", "en")
        .env_remove("CLAUDECODE")
        .env_remove("ANVIL_ADAPTER")
        .output()
        .expect("spawn anvil");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(out.status.success(), "anvil {args:?}: {text}{}", String::from_utf8_lossy(&out.stderr));
    text
}

fn repo(home: &Path, adapter: &str) -> TempDir {
    let dir = TempDir::new().expect("repo");
    let root = dir.path();
    Command::new("git").args(["init", "-q"]).current_dir(root).output().expect("git init");
    fs::write(root.join("AGENTS.md"), "# Team agents\n").expect("AGENTS.md");
    anvil(root, home, &["init", "--adapter", adapter, "--sonar", "no", "--architecture", "none"]);
    dir
}

fn adapters(root: &Path) -> String {
    let config: Value = serde_json::from_str(
        &fs::read_to_string(root.join(".harness/config.json")).expect("config"),
    )
    .expect("config JSON");
    config["adapters"].as_str().unwrap_or_default().to_owned()
}

#[test]
fn setup_in_a_repository_wired_for_antigravity_wires_claude_code_and_keeps_the_agents_local() {
    let home = TempDir::new().expect("home");
    let dir = repo(home.path(), "antigravity");
    let root = dir.path();
    assert!(!root.join(".claude/settings.json").exists());

    let text = anvil(root, home.path(), &["orchestrator", "setup", "--model", "opus"]);
    assert!(text.contains("note: wired Claude Code for orchestrator mode"), "{text}");
    assert!(text.contains("/orchestrate <task>"), "a way that works in VS Code too: {text}");
    assert_eq!(adapters(root), "all");
    let settings = fs::read_to_string(root.join(".claude/settings.json")).expect("hooks");
    assert!(settings.contains("anvil hook PreToolUse --adapter claude"), "{settings}");
    assert!(root.join(".mcp.json").is_file());
    let local = fs::read_to_string(root.join(".claude/settings.local.json")).expect("local");
    assert!(local.contains("\"enabledMcpjsonServers\"") && local.contains("\"anvil\""), "{local}");

    let gitignore = fs::read_to_string(root.join(".gitignore")).expect(".gitignore");
    for line in [
        "/.claude/agents/anvil-orchestrator.md",
        "/.claude/agents/anvil-executor.md",
        "/.claude/skills/orchestrate/",
        "/.claude/settings.local.json",
    ] {
        assert!(gitignore.lines().any(|l| l == line), "{line} missing: {gitignore}");
    }
}

#[test]
fn an_antigravity_executor_in_a_claude_code_repository_gets_the_antigravity_hooks() {
    let home = TempDir::new().expect("home");
    let dir = repo(home.path(), "claude");
    let root = dir.path();
    assert!(!root.join(".agents/hooks.json").exists());

    let text = anvil(
        root,
        home.path(),
        &[
            "orchestrator",
            "setup",
            "--executor-model",
            "agy:gemini-4-carbon",
            "--executor-effort",
            "low",
        ],
    );
    assert!(text.contains("note: wired Antigravity (agy executor)"), "{text}");
    let hooks = fs::read_to_string(root.join(".agents/hooks.json")).expect("agy hooks");
    assert!(hooks.contains("anvil hook"), "{hooks}");
    assert_eq!(adapters(root), "all");

    let again = anvil(root, home.path(), &["orchestrator", "on"]);
    assert!(!again.contains("note: wired"), "already wired: {again}");
}
