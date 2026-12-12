//! Claude Code events end to end: `anvil sync` makes the gating hooks fail closed and registers
//! `PreSkillShellCommand` and `Interrupt`; the security guard refuses a skill's inline shell
//! command; an interrupted turn tells the next prompt what went unchecked; long shell output
//! reaches the model shortened, with the full log on disk.

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};
use tempfile::TempDir;

/// A git repository initialised for Claude Code, with its own global `.anvil`.
struct Repo {
    dir: TempDir,
    home: TempDir,
}

impl Repo {
    fn new() -> Self {
        let repo = Self { dir: TempDir::new().expect("repo"), home: TempDir::new().expect("home") };
        let git = Command::new("git").args(["init", "-q"]).current_dir(repo.root()).output();
        assert!(git.expect("git").status.success(), "git init");
        repo.ok(&["init", "--adapter", "claude", "--sonar", "no", "--architecture", "none"]);
        repo
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn ok(&self, args: &[&str]) -> String {
        let out = self.run(args, None);
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(
            out.status.success(),
            "anvil {args:?}: {text}{}",
            String::from_utf8_lossy(&out.stderr)
        );
        text
    }

    fn run(&self, args: &[&str], stdin: Option<&str>) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_anvil"))
            .args(args)
            .current_dir(self.root())
            .env("ANVIL_HOME", self.home.path())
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

    /// Runs a Claude Code hook and parses what it printed.
    fn hook(&self, event: &str, mut payload: Value) -> Value {
        payload["cwd"] = json!(self.root().to_string_lossy());
        payload["session_id"] = json!("s1");
        let out = self.run(&["hook", event, "--adapter", "claude"], Some(&payload.to_string()));
        let text = String::from_utf8_lossy(&out.stdout);
        serde_json::from_str(text.trim()).unwrap_or_else(|_| panic!("hook JSON: {text}"))
    }

    fn settings(&self) -> Value {
        let raw = std::fs::read_to_string(self.root().join(".claude/settings.json")).expect("read");
        serde_json::from_str(&raw).expect("settings JSON")
    }
}

/// The Anvil hook item registered for `event`.
fn anvil_item(settings: &Value, event: &str) -> Value {
    settings["hooks"][event]
        .as_array()
        .and_then(|groups| {
            groups.iter().find_map(|g| {
                g["hooks"]
                    .as_array()?
                    .iter()
                    .find(|h| h["command"].as_str().is_some_and(|c| c.starts_with("anvil hook ")))
            })
        })
        .cloned()
        .unwrap_or_else(|| panic!("no Anvil hook for {event}"))
}

#[test]
fn sync_makes_the_gating_hooks_fail_closed_and_registers_the_new_events() {
    let repo = Repo::new();
    let settings = repo.settings();
    for event in ["PreToolUse", "PreSkillShellCommand"] {
        assert_eq!(anvil_item(&settings, event)["onFailure"], "block", "{event} fails closed");
    }
    for event in ["PostToolUse", "Stop", "SessionStart", "UserPromptSubmit", "Interrupt"] {
        assert!(anvil_item(&settings, event).get("onFailure").is_none(), "{event} stays open");
    }

    let config_path = repo.root().join(".harness/config.json");
    let mut config: Value =
        serde_json::from_str(&std::fs::read_to_string(&config_path).expect("config"))
            .expect("json");
    config["hooks"] = json!({ "fail_closed": false });
    std::fs::write(&config_path, config.to_string()).expect("write config");
    repo.ok(&["sync"]);
    let settings = repo.settings();
    assert!(anvil_item(&settings, "PreToolUse").get("onFailure").is_none(), "switched off");
}

#[test]
fn the_guard_refuses_a_destructive_skill_shell_command_and_lets_a_harmless_one_run() {
    let repo = Repo::new();
    let refused = repo.hook(
        "PreSkillShellCommand",
        json!({
            "hook_event_name": "PreSkillShellCommand",
            "tool_name": "Bash",
            "tool_input": { "command": "git push --force origin main" },
            "command_name": "deploy",
            "command_source": "projectSettings",
            "invoked_by": "user",
        }),
    );
    let specific = &refused["hookSpecificOutput"];
    assert_eq!(specific["hookEventName"], "PreSkillShellCommand");
    assert_eq!(specific["permissionDecision"], "deny", "{refused}");
    assert!(specific["permissionDecisionReason"].as_str().unwrap_or("").contains("`deploy`"));

    let harmless = repo.hook(
        "PreSkillShellCommand",
        json!({
            "hook_event_name": "PreSkillShellCommand",
            "tool_name": "Bash",
            "tool_input": { "command": "git status --short" },
            "command_name": "pr-summary",
        }),
    );
    assert_eq!(harmless, json!({}), "a harmless command runs");
}

#[test]
fn an_interrupted_turn_warns_the_next_prompt_once_about_its_unchecked_changes() {
    let repo = Repo::new();
    repo.hook("SessionStart", json!({ "hook_event_name": "SessionStart", "source": "startup" }));
    std::fs::write(repo.root().join("notes.md"), "draft\n").expect("write");
    let ignored = repo.hook(
        "Interrupt",
        json!({ "hook_event_name": "Interrupt", "source": "user", "reason": "stop", "via": "terminal" }),
    );
    assert_eq!(ignored, json!({}), "Claude Code ignores Interrupt output");

    let prompt = json!({ "hook_event_name": "UserPromptSubmit", "prompt": "try another way" });
    let first = repo.hook("user-prompt-submit", prompt.clone()).to_string();
    assert!(first.contains("stopped by the user (stop)"), "{first}");
    assert!(first.contains("notes.md"), "{first}");
    let second = repo.hook("user-prompt-submit", prompt).to_string();
    assert!(!second.contains("stopped by the user"), "told once: {second}");

    let stats = repo.ok(&["stats"]);
    assert!(stats.contains("user/stop"), "{stats}");
}

#[test]
fn a_rewind_owes_the_next_prompt_nothing() {
    let repo = Repo::new();
    repo.hook("SessionStart", json!({ "hook_event_name": "SessionStart", "source": "startup" }));
    std::fs::write(repo.root().join("notes.md"), "draft\n").expect("write");
    repo.hook(
        "Interrupt",
        json!({ "hook_event_name": "Interrupt", "source": "user", "reason": "rewind" }),
    );
    let next = repo
        .hook(
            "user-prompt-submit",
            json!({ "hook_event_name": "UserPromptSubmit", "prompt": "go on" }),
        )
        .to_string();
    assert!(!next.contains("stopped by"), "{next}");
}

#[test]
fn long_shell_output_reaches_the_model_shortened_with_the_full_log_on_disk() {
    let repo = Repo::new();
    let stdout: String = (0..2000).map(|i| format!("compiling unit {i}\n")).collect();
    let rendered = repo.hook(
        "PostToolUse",
        json!({
            "hook_event_name": "PostToolUse",
            "tool_name": "Bash",
            "tool_input": { "command": "make all" },
            "tool_response": { "stdout": stdout, "stderr": "", "interrupted": false, "isImage": false },
        }),
    );
    let updated = &rendered["hookSpecificOutput"]["updatedToolOutput"];
    assert_eq!(rendered["hookSpecificOutput"]["hookEventName"], "PostToolUse");
    let short = updated["stdout"].as_str().expect("stdout");
    assert!(short.lines().count() < 300, "{}", short.lines().count());
    assert!(short.contains("compiling unit 1999"), "keeps the tail");
    assert_eq!(updated["interrupted"], false);
    assert!(updated.get("exitCode").is_none(), "only the tool's own fields");
    let log = short
        .split('`')
        .find(|part| part.starts_with(".harness/.state/logs/"))
        .expect("names the log");
    let full = std::fs::read_to_string(repo.root().join(log)).expect("log on disk");
    assert_eq!(full, stdout);

    let small = repo.hook(
        "PostToolUse",
        json!({
            "hook_event_name": "PostToolUse",
            "tool_name": "Bash",
            "tool_input": { "command": "ls" },
            "tool_response": { "stdout": "a\nb\n", "stderr": "", "interrupted": false, "isImage": false },
        }),
    );
    assert!(small["hookSpecificOutput"].get("updatedToolOutput").is_none(), "{small}");
}

#[test]
fn doctor_security_reports_the_ten_mechanisms_and_no_probe_gets_past_the_guard() {
    let repo = Repo::new();
    let report: Value =
        serde_json::from_str(repo.ok(&["doctor", "--security", "--json"]).trim()).expect("JSON");
    let mechanisms = report["mechanisms"].as_array().expect("mechanisms");
    assert_eq!(mechanisms.len(), 10);
    let trust = mechanisms.iter().find(|m| m["id"] == "project_trust").expect("trust");
    assert_eq!(trust["state"], "on", "a fresh sync fails closed: {trust}");
    assert_eq!(report["missed"], 0, "{report}");
    assert!(report["probes"].as_array().expect("probes").len() >= 20);

    repo.ok(&["guard", "add", "allow", "rm -rf"]);
    let out = repo.run(&["doctor", "--security", "--json"], None);
    assert_eq!(out.status.code(), Some(1), "an allow pattern opens a blind spot");
}

#[test]
fn pins_and_the_working_rules_come_back_after_a_compaction() {
    let repo = Repo::new();
    repo.ok(&["pin", "add", "do", "not", "touch", "the", "billing", "module"]);
    assert!(repo.ok(&["pin", "list"]).contains("1. do not touch the billing module"));

    let startup = repo
        .hook("SessionStart", json!({ "hook_event_name": "SessionStart", "source": "startup" }));
    let text = startup.to_string();
    assert!(text.contains("do not touch the billing module"), "{text}");
    assert!(!text.contains("was compacted"), "{text}");

    let compact = repo
        .hook("SessionStart", json!({ "hook_event_name": "SessionStart", "source": "compact" }));
    let text = compact.to_string();
    assert!(text.contains("do not touch the billing module"), "{text}");
    assert!(text.contains("was compacted") && text.contains("one task at a time"), "{text}");

    repo.ok(&["pin", "remove", "--all"]);
    let after = repo
        .hook("SessionStart", json!({ "hook_event_name": "SessionStart", "source": "startup" }));
    assert!(!after.to_string().contains("billing"));
}
