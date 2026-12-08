//! Brief replies end to end: `anvil brief` stores the person's choice in the global config, and the
//! prompt and session-start hooks give each session the rules once, then a reminder line, then one
//! notice when it is switched off, for both adapters.

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};
use tempfile::TempDir;

const RULES: &str = "[info][brief-replies]: ON. The person turned on brief replies";
const REMINDER: &str = "[info][brief-replies]: ON. Brief replies (rules given earlier";
const OFF: &str = "[info][brief-replies]: OFF now.";
const ANY: &str = "[info][brief-replies]";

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

    fn status(&self) -> Value {
        serde_json::from_str(&self.ok(&["brief", "status", "--json"])).expect("status JSON")
    }

    /// Everything a Claude Code hook printed, as text, so the notice is found wherever it sits.
    fn claude(&self, event: &str, hook_event_name: &str, session: &str) -> String {
        let payload = json!({
            "hook_event_name": hook_event_name,
            "session_id": session,
            "source": "compact",
            "cwd": self.root().to_string_lossy(),
            "prompt": "carry on with the next step",
        });
        self.hook("claude", event, &payload)
    }

    fn prompt(&self, session: &str) -> String {
        self.claude("user-prompt-submit", "UserPromptSubmit", session)
    }

    fn hook(&self, adapter: &str, event: &str, payload: &Value) -> String {
        let out = self.run(&["hook", event, "--adapter", adapter], Some(&payload.to_string()));
        assert!(out.status.success(), "hook {event}: {}", String::from_utf8_lossy(&out.stderr));
        let rendered: Value = serde_json::from_slice(&out.stdout).expect("hook JSON");
        rendered.to_string().replace("\\\"", "\"")
    }
}

#[test]
fn a_session_gets_the_rules_once_then_a_reminder_and_one_notice_when_switched_off() {
    let repo = Repo::new();
    assert_eq!(repo.status(), json!({ "initialized": true, "enabled": false }));
    assert!(!repo.prompt("a").contains(ANY), "off by default");

    assert!(repo.ok(&["brief", "on"]).contains("brief replies on"));
    assert_eq!(repo.status(), json!({ "initialized": true, "enabled": true }));
    let config = std::fs::read_to_string(repo.home.path().join("config.json")).expect("config");
    assert!(config.contains("\"brief\": true"), "{config}");

    assert!(repo.prompt("a").contains(RULES));
    let again = repo.prompt("a");
    assert!(again.contains(REMINDER) && !again.contains(RULES), "{again}");
    assert!(repo.prompt("b").contains(RULES), "another session gets its own rules");

    let compacted = repo.claude("SessionStart", "SessionStart", "a");
    assert!(compacted.contains(RULES), "a fresh context gets the rules again: {compacted}");
    assert!(repo.prompt("a").contains(REMINDER));

    assert!(repo.ok(&["brief", "off"]).contains("brief replies off"));
    assert!(repo.prompt("a").contains(OFF));
    assert!(!repo.prompt("a").contains(ANY), "the notice is given once");
}

#[test]
fn antigravity_prompts_carry_the_rules_too() {
    let repo = Repo::new();
    repo.ok(&["brief", "on"]);
    let payload = json!({
        "hookEventName": "PreInvocation",
        "cwd": repo.root().to_string_lossy(),
        "lastUserInput": "carry on with the next step",
    });
    let first = repo.hook("antigravity", "pre-invocation", &payload);
    assert!(first.contains("ON. The person turned on brief replies"), "{first}");
}
