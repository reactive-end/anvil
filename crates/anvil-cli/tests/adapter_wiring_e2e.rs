//! A repository whose only agent file is `AGENTS.md`, set up from Claude Code (its terminal, a hook,
//! or the IDE extension's terminal, all of which set `CLAUDECODE=1`): `anvil init` wires Claude Code
//! too and says why, and a repository already wired for Antigravity only is flagged by `anvil sync`
//! and `anvil doctor`.

use std::path::Path;
use std::process::{Command, Output};

use tempfile::TempDir;

fn anvil(root: &Path, home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_anvil"))
        .args(args)
        .current_dir(root)
        .env("ANVIL_HOME", home)
        .env("NO_COLOR", "1")
        .env("ANVIL_NO_AUTO_DAEMON", "1")
        .env("ANVIL_LANG", "en")
        .env("CLAUDECODE", "1")
        .env_remove("ANVIL_ADAPTER")
        .output()
        .expect("spawn anvil")
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn repo_with_agents_md() -> (TempDir, TempDir) {
    let dir = TempDir::new().expect("repo");
    let home = TempDir::new().expect("home");
    std::fs::write(dir.path().join("AGENTS.md"), "# Team agents\n").expect("AGENTS.md");
    (dir, home)
}

#[test]
fn init_from_claude_code_wires_claude_code_next_to_agents_md() {
    let (dir, home) = repo_with_agents_md();
    let out = anvil(dir.path(), home.path(), &["init", "--sonar", "no", "--architecture", "none"]);
    let text = stdout(&out);
    assert!(out.status.success(), "{text}{}", String::from_utf8_lossy(&out.stderr));
    assert!(text.contains("note: adapters: all"), "{text}");
    assert!(text.contains("this runs inside Claude Code"), "{text}");

    let settings = std::fs::read_to_string(dir.path().join(".claude/settings.json")).expect("read");
    assert!(settings.contains("anvil hook PreToolUse --adapter claude"), "{settings}");
    assert!(dir.path().join(".mcp.json").is_file());
    assert!(dir.path().join(".agents/hooks.json").is_file(), "Antigravity stays wired");
}

#[test]
fn a_repository_wired_for_antigravity_only_is_flagged_inside_claude_code() {
    let (dir, home) = repo_with_agents_md();
    let init = anvil(
        dir.path(),
        home.path(),
        &["init", "--adapter", "antigravity", "--sonar", "no", "--architecture", "none"],
    );
    assert!(init.status.success(), "{}", stdout(&init));
    assert!(!dir.path().join(".claude/settings.json").exists());

    let sync = stdout(&anvil(dir.path(), home.path(), &["sync"]));
    assert!(sync.contains("warning: Claude Code is in use"), "{sync}");
    assert!(sync.contains("anvil sync --adapter all"), "{sync}");

    let report = stdout(&anvil(dir.path(), home.path(), &["doctor"]));
    let row = report.lines().find(|l| l.contains("claude code")).unwrap_or_default();
    assert!(row.starts_with("[WARN]") && row.contains("`antigravity`"), "{report}");

    let fixed = anvil(dir.path(), home.path(), &["sync", "--adapter", "all"]);
    assert!(fixed.status.success());
    assert!(!stdout(&fixed).contains("warning: Claude Code is in use"));
    assert!(dir.path().join(".claude/settings.json").is_file());
}
