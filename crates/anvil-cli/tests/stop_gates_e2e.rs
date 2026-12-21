//! The code gates of `Stop`: they judge the turn again after a hold, a bounded number of times, and
//! never read a failure of their own (git, a corrupt rule, an invalid config) as a clean turn.

use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};
use tempfile::TempDir;

const SESSION: &str = "sess-gates";
const BAD: &str = "// @ts-ignore\nexport const total: number = 'x';\n";
const GOOD: &str = "export const total: number = 1;\n";

struct Repo {
    dir: TempDir,
    home: TempDir,
}

impl Repo {
    fn new() -> Self {
        let repo = Self { dir: TempDir::new().expect("repo"), home: TempDir::new().expect("home") };
        repo.git(&["init", "-q"]);
        repo.git(&["config", "user.name", "Dev"]);
        repo.git(&["config", "user.email", "dev@example.com"]);
        repo.write("package.json", r#"{"name":"shop","version":"1.0.0"}"#);
        repo.ok(&["init", "--adapter", "claude", "--sonar", "no", "--architecture", "none"]);
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-qm", "base"]);
        repo.prompt();
        repo
    }

    fn prompt(&self) {
        self.hook("user-prompt-submit", json!({ "prompt": "add the total" }));
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command
            .current_dir(self.root())
            .env("ANVIL_HOME", self.home.path())
            .env("ANVIL_NO_AUTO_DAEMON", "1")
            .env("ANVIL_LANG", "en")
            .env("NO_COLOR", "1");
        command
    }

    fn git(&self, args: &[&str]) {
        let out = self.command("git").args(args).output().expect("git");
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }

    fn anvil(&self, args: &[&str], stdin: &str) -> Output {
        let mut child = self
            .command(env!("CARGO_BIN_EXE_anvil"))
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn anvil");
        child.stdin.take().expect("pipe").write_all(stdin.as_bytes()).expect("stdin");
        child.wait_with_output().expect("wait")
    }

    fn ok(&self, args: &[&str]) -> String {
        let out = self.anvil(args, "");
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(
            out.status.success(),
            "anvil {args:?}: {text}{}",
            String::from_utf8_lossy(&out.stderr)
        );
        text
    }

    fn write(&self, rel: &str, text: &str) {
        let path = self.root().join(rel);
        fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        fs::write(path, text).expect("write");
    }

    fn hook(&self, event: &str, fields: Value) -> Value {
        let mut payload = json!({ "session_id": SESSION, "cwd": self.root().to_string_lossy() });
        let extra = fields.as_object().expect("fields").clone();
        payload.as_object_mut().expect("payload").extend(extra);
        let out = self.anvil(&["hook", event, "--adapter", "claude"], &payload.to_string());
        assert!(out.status.success(), "{event}: {}", String::from_utf8_lossy(&out.stderr));
        serde_json::from_slice(&out.stdout).expect("hook json")
    }

    /// The agent writes `rel` with its edit tool.
    fn edit(&self, rel: &str, text: &str) {
        self.write(rel, text);
        let file = self.root().join(rel);
        self.hook(
            "post-tool-use",
            json!({
                "tool_name": "Write",
                "tool_input": { "file_path": file.to_string_lossy(), "content": text },
                "tool_response": {},
            }),
        );
    }

    /// The answer of `Stop`; `again` is the one after a hold.
    fn stop(&self, again: bool) -> Value {
        self.hook("stop", json!({ "stop_hook_active": again }))
    }

    /// Whether the code gate holds the turn.
    fn held(&self, again: bool) -> bool {
        let out = self.stop(again);
        let reason = out["reason"].as_str().unwrap_or_default();
        out["decision"] == "block" && reason.contains("Tier 0 check failed")
    }
}

#[test]
fn a_finding_left_in_place_is_held_again_but_not_forever() {
    let repo = Repo::new();
    repo.edit("src/total.ts", BAD);
    assert!(repo.held(false));
    assert!(repo.held(true), "still there: the turn may not end");
    assert!(repo.held(true));
    let last = repo.stop(true);
    assert_ne!(last["decision"], "block", "{last}");
    assert!(last.to_string().contains("a person should look"), "{last}");
    repo.prompt();
    assert!(repo.held(false), "the next turn starts over");
}

#[test]
fn fixing_the_finding_lets_the_turn_end_and_a_new_one_does_not() {
    let repo = Repo::new();
    repo.edit("src/total.ts", BAD);
    assert!(repo.held(false));
    repo.edit("src/total.ts", GOOD);
    repo.edit("src/other.ts", BAD);
    assert!(repo.held(true), "broken while fixing the first one");
    repo.edit("src/other.ts", GOOD);
    assert!(!repo.held(true));
}

#[test]
fn a_corrupt_rule_is_reported_and_does_not_switch_the_others_off() {
    let repo = Repo::new();
    repo.write(
        ".harness/rules/no-eval.json",
        r#"{"id":"no-eval","rule_name":"no-eval","description":"no eval","pattern":"\\beval\\(","severity":"error","file_globs":[],"languages":[],"recurrence_at_promotion":2,"promoted_at":"2026-01-01T00:00:00Z"}"#,
    );
    repo.write(".harness/rules/broken.json", "{");
    repo.write("src/run.ts", "export const run = (a: string) => eval(a);\n");
    let out = repo.anvil(&["check"], "");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(!out.status.success(), "{text}");
    assert!(text.contains("broken.json"), "{text}");
    assert!(!text.contains("no-eval.json"), "{text}");
    assert!(text.contains("no-eval"), "the valid rule still applies: {text}");
}

#[test]
fn a_git_failure_is_not_a_turn_without_changes() {
    let repo = Repo::new();
    repo.edit("src/total.ts", BAD);
    fs::write(repo.root().join(".git/index"), "not an index").expect("corrupt");
    let out = repo.stop(false);
    assert_ne!(out["decision"], "block");
    assert!(out.to_string().contains("the Stop checks did not run"), "{out}");
}

#[test]
fn an_invalid_config_keeps_the_last_valid_deny_patterns() {
    let repo = Repo::new();
    repo.ok(&["guard", "add", "deny", "npm publish"]);
    repo.prompt();
    let decide = || {
        let input = json!({ "command": "npm publish" });
        repo.hook("pre-tool-use", json!({ "tool_name": "Bash", "tool_input": input }))
            .pointer("/hookSpecificOutput/permissionDecision")
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    assert_eq!(decide().as_deref(), Some("deny"));
    fs::write(repo.root().join(".harness/config.json"), "{ \"security_guard\": ").expect("break");
    assert_eq!(decide().as_deref(), Some("deny"), "the last valid config still rules");
}
