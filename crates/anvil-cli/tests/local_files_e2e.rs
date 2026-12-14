//! The skills Anvil writes per adapter and the task ledger stay out of git: `anvil sync` lists them
//! in a managed `.gitignore` block and stops tracking what a repository already committed (the
//! files stay on disk), a fresh clone's session start writes the skills it lacks, and `share` in
//! `.harness/config.json` keeps either one committed.

use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};
use tempfile::TempDir;

const BLOCK_START: &str = "# anvil:local:start";

fn git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("git").args(args).current_dir(root).output().expect("git");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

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

fn session_start(root: &Path, home: &Path) -> String {
    let payload = json!({
        "hook_event_name": "SessionStart",
        "session_id": "clone",
        "cwd": root.to_string_lossy(),
        "source": "startup",
    });
    let out = anvil(
        root,
        home,
        &["hook", "SessionStart", "--adapter", "claude"],
        Some(&payload.to_string()),
    );
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let value: Value = serde_json::from_slice(&out.stdout).expect("hook JSON");
    value["hookSpecificOutput"]["additionalContext"].as_str().unwrap_or_default().to_owned()
}

/// A git repository set up for Claude Code, with one task recorded.
fn repo(home: &Path) -> TempDir {
    let dir = TempDir::new().expect("repo");
    let root = dir.path();
    git(root, &["init", "-q"]);
    git(root, &["config", "user.name", "Reviewer"]);
    git(root, &["config", "user.email", "reviewer@example.com"]);
    fs::write(root.join("README.md"), "# Shop\n").expect("readme");
    ok(root, home, &["init", "--adapter", "claude", "--sonar", "no", "--architecture", "none"]);
    ok(root, home, &["tasks", "start", "Add a login page"]);
    dir
}

fn tracked(root: &Path, path: &str) -> Vec<String> {
    git(root, &["ls-files", "--", path]).lines().map(str::to_owned).collect()
}

fn set_share(root: &Path, share: Value) {
    let path = root.join(".harness/config.json");
    let mut config: Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("config")).expect("config JSON");
    config["share"] = share;
    fs::write(&path, serde_json::to_string_pretty(&config).expect("json")).expect("write config");
}

/// The `.gitignore` block lists the built-in skills and the task ledger.
fn assert_local_block(root: &Path) {
    let gitignore = fs::read_to_string(root.join(".gitignore")).expect(".gitignore");
    assert!(gitignore.contains(BLOCK_START), "{gitignore}");
    for line in [
        "/.claude/skills/visual-qa/",
        "/.claude/skills/living-docs/",
        "/.harness/tasks/",
        "/tasks.json",
    ] {
        assert!(gitignore.lines().any(|l| l == line), "{line} missing: {gitignore}");
    }
}

/// A clone of `root` starts without skills or tasks, and its first session writes the skills.
fn assert_clone_gets_its_skills(root: &Path, home: &Path) {
    let clones = TempDir::new().expect("clones");
    let clone = clones.path().join("shop");
    git(clones.path(), &["clone", "-q", &root.to_string_lossy(), "shop"]);
    assert!(!clone.join(".claude/skills/visual-qa").exists());
    assert!(!clone.join("tasks.json").exists(), "a teammate starts with no tasks");
    let context = session_start(&clone, home);
    assert!(context.contains("Wrote this clone's Anvil skills"), "{context}");
    assert!(clone.join(".claude/skills/visual-qa/SKILL.md").is_file());
    assert!(clone.join(".claude/skills/living-docs/SKILL.md").is_file());
    assert!(git(&clone, &["status", "--porcelain"]).trim().is_empty(), "nothing to commit");
    assert!(!session_start(&clone, home).contains("Wrote this clone's"), "only once");
}

#[test]
fn skills_and_tasks_stay_on_disk_but_out_of_git_and_a_clone_gets_its_own_skills() {
    let home = TempDir::new().expect("home");
    let dir = repo(home.path());
    let root = dir.path();
    assert_local_block(root);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "set up anvil"]);
    assert!(tracked(root, ".claude/skills").is_empty(), "skills are not committed");
    assert!(tracked(root, ".harness/tasks").is_empty() && tracked(root, "tasks.json").is_empty());
    assert!(!tracked(root, ".claude/settings.json").is_empty(), "the hooks stay shared");
    assert!(root.join(".claude/skills/visual-qa/SKILL.md").is_file(), "the agent still reads it");
    assert!(root.join("tasks.json").is_file());
    assert_clone_gets_its_skills(root, home.path());
}

#[test]
fn a_repository_that_committed_them_stops_tracking_them_and_share_keeps_them_committed() {
    let home = TempDir::new().expect("home");
    let dir = repo(home.path());
    let root = dir.path();
    git(root, &["add", "-A"]);
    git(root, &["add", "-f", ".claude/skills", ".harness/tasks", "tasks.json"]);
    git(root, &["commit", "-qm", "an older anvil committed them"]);
    assert!(!tracked(root, ".claude/skills/visual-qa").is_empty());

    let text = ok(root, home.path(), &["sync"]);
    assert!(text.contains("stopped tracking"), "{text}");
    assert!(tracked(root, ".claude/skills").is_empty() && tracked(root, "tasks.json").is_empty());
    assert!(root.join(".claude/skills/visual-qa/SKILL.md").is_file(), "kept on disk");
    assert!(root.join("tasks.json").is_file(), "kept on disk");

    set_share(root, json!({ "skills": true, "tasks": true }));
    ok(root, home.path(), &["sync"]);
    let gitignore = fs::read_to_string(root.join(".gitignore")).expect(".gitignore");
    assert!(
        !gitignore.contains("/.claude/skills/") && !gitignore.contains("/tasks.json"),
        "only the per-person settings stay listed: {gitignore}"
    );
    git(root, &["add", "-A"]);
    assert!(!tracked(root, ".claude/skills/visual-qa").is_empty(), "shared again");
    assert!(!tracked(root, "tasks.json").is_empty(), "shared again");
}
