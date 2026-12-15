//! `Stop` holds the agent once while a large change has no document, whatever way the work ended:
//! with a task or without one, committed or not. Driven through the hooks as Claude Code does.

use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};
use tempfile::TempDir;

const SESSION: &str = "sess-hold";

struct Repo {
    dir: TempDir,
    home: TempDir,
}

impl Repo {
    /// A repository committed long ago with an `orders` module, and its docs when `with_docs`.
    fn new(with_docs: bool) -> Self {
        let repo = Self { dir: TempDir::new().expect("repo"), home: TempDir::new().expect("home") };
        repo.git(&["init", "-q"]);
        repo.git(&["config", "user.name", "Dev"]);
        repo.git(&["config", "user.email", "dev@example.com"]);
        repo.write("package.json", r#"{"name":"shop","version":"1.0.0"}"#);
        repo.write(
            "src/orders/orders.ts",
            "export function total(a: number): number {\n  return a;\n}\n",
        );
        repo.ok(&["init", "--adapter", "claude", "--sonar", "no", "--architecture", "none"]);
        repo.ok(&["graph", "build"]);
        if with_docs {
            repo.ok(&["docs", "init"]);
            repo.ok(&["docs", "new", "orders", "--project", "shop", "--paths", "src/orders/**"]);
            repo.fill("orders");
        }
        repo.git(&["add", "-A"]);
        repo.command("git")
            .args(["commit", "-qm", "base"])
            .env("GIT_COMMITTER_DATE", "2020-01-01T00:00:00Z")
            .status()
            .expect("commit");
        repo.hook("user-prompt-submit", json!({ "prompt": "add a login module" }));
        repo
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

    /// The agent commits everything from its shell.
    fn commit(&self) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-qm", "feat: login"]);
        self.hook(
            "post-tool-use",
            json!({
                "tool_name": "Bash",
                "tool_input": { "command": "git add -A && git commit -qm 'feat: login'" },
                "tool_response": { "stdout": "" },
            }),
        );
    }

    /// The user's next prompt, at least a second later: git dates commits by the second.
    fn next_turn(&self, prompt: &str) {
        std::thread::sleep(std::time::Duration::from_millis(1100));
        self.hook("user-prompt-submit", json!({ "prompt": prompt }));
        std::thread::sleep(std::time::Duration::from_millis(1100));
    }

    /// Why `Stop` holds the agent, if it does. `again` is the `Stop` after a held one.
    fn held(&self, again: bool) -> Option<String> {
        let out = self.hook("stop", json!({ "stop_hook_active": again }));
        (out["decision"] == "block").then(|| out["reason"].as_str().expect("reason").to_owned())
    }

    /// The agent writes every section of a concept and refreshes it.
    fn fill(&self, module: &str) {
        let path = self.root().join(format!(".harness/docs/shop/{module}/overview.md"));
        let text = fs::read_to_string(&path).expect("concept");
        let written: Vec<&str> = text
            .lines()
            .map(
                |line| {
                    if line.starts_with('_') && line.ends_with('_') { "Real text." } else { line }
                },
            )
            .collect();
        fs::write(&path, written.join("\n") + "\n").expect("fill");
        self.ok(&["docs", "refresh", &format!("shop/{module}")]);
    }
}

fn login() -> String {
    (0..15)
        .map(|i| format!("export function login{i}(user: string): string {{\n  return user;\n}}\n"))
        .collect()
}

fn assert_asks_for_login(reason: Option<String>) {
    let reason = reason.expect("held for the docs");
    assert!(reason.contains("not documented yet"), "{reason}");
    assert!(
        reason.contains("anvil docs new login --project shop --paths 'src/login/**'"),
        "{reason}"
    );
}

#[test]
fn the_agent_documents_the_module_and_finishes() {
    let repo = Repo::new(true);
    repo.ok(&["tasks", "start", "--id", "T-1", "Add login"]);
    repo.edit("src/login/login.ts", &login());
    let closed = repo.ok(&["tasks", "done", "T-1", "Login added"]);
    assert!(closed.contains("anvil docs new login"), "{closed}");
    assert_asks_for_login(repo.held(false));

    repo.ok(&["docs", "new", "login", "--project", "shop", "--paths", "src/login/**"]);
    let hints = repo.held(true).expect("a template is not a document");
    assert!(hints.contains("`shop/login` still has template hints"), "{hints}");
    repo.fill("login");
    assert_eq!(repo.held(true), None);
}

/// Work stays uncommitted over several turns: each one answers for its own changes.
#[test]
fn later_turns_answer_only_for_what_they_change() {
    let repo = Repo::new(true);
    let mut code = login();
    repo.edit("src/login/login.ts", &code);
    repo.ok(&["docs", "new", "login", "--project", "shop", "--paths", "src/login/**"]);
    repo.fill("login");
    repo.ok(&["tasks", "record", "Add login", "Login added"]);
    assert_eq!(repo.held(false), None);

    repo.next_turn("rename one thing");
    code.push_str("export const LIMIT = 3;\n");
    repo.edit("src/login/login.ts", &code);
    repo.ok(&["tasks", "skip", "tweak"]);
    assert_eq!(repo.held(false), None, "one line of a documented module");

    repo.next_turn("commit it");
    repo.commit();
    assert_eq!(repo.held(false), None, "a turn that only commits");

    repo.next_turn("add the logout to the login module");
    repo.edit("src/login/login.ts", &format!("{code}{}", login().replace("login", "logout")));
    repo.ok(&["tasks", "record", "Add logout", "Logout added"]);
    let reason = repo.held(false).expect("held");
    assert!(reason.contains("`shop/login` documents code that changed a lot"), "{reason}");
}

#[test]
fn work_committed_before_the_task_closes_is_held_too() {
    let repo = Repo::new(true);
    repo.ok(&["tasks", "start", "--id", "T-1", "Add login"]);
    repo.edit("src/login/login.ts", &login());
    std::thread::sleep(std::time::Duration::from_millis(1100));
    repo.commit();
    let closed = repo.ok(&["tasks", "done", "T-1", "Login added"]);
    assert!(closed.contains("anvil docs new login"), "{closed}");
    assert_asks_for_login(repo.held(false));
    assert_eq!(repo.held(true), None, "asked once: the agent can decline and finish");

    repo.hook("user-prompt-submit", json!({ "prompt": "now the logout" }));
    repo.edit("src/login/login.ts", &format!("{}export const A = 1;\n", login()));
    repo.ok(&["tasks", "skip", "small tweak"]);
    assert_eq!(repo.held(false), None, "declined for the rest of the session");
}

#[test]
fn work_committed_without_a_task_is_held() {
    let repo = Repo::new(true);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    repo.edit("src/login/login.ts", &login());
    repo.commit();
    assert_asks_for_login(repo.held(false));
    assert_eq!(repo.held(true), None);
}

#[test]
fn skipping_or_recording_the_task_does_not_skip_the_docs() {
    let skipped = Repo::new(true);
    skipped.edit("src/login/login.ts", &login());
    let first = skipped.held(false).expect("a task decision first");
    assert!(first.contains("task decision"), "{first}");
    skipped.ok(&["tasks", "skip", "small"]);
    assert_asks_for_login(skipped.held(true));

    let recorded = Repo::new(true);
    recorded.edit("src/login/login.ts", &login());
    let steps = recorded.ok(&["tasks", "record", "Add login", "Login added"]);
    assert!(steps.contains("anvil docs new login"), "{steps}");
    assert_asks_for_login(recorded.held(false));
}

#[test]
fn a_repository_without_docs_starts_them_with_the_changed_module() {
    let repo = Repo::new(false);
    repo.ok(&["tasks", "start", "--id", "T-1", "Add login"]);
    repo.edit("src/login/login.ts", &login());
    repo.ok(&["tasks", "done", "T-1", "Login added"]);
    let reason = repo.held(false).expect("held");
    assert!(reason.contains("run `anvil docs init` first"), "{reason}");
    assert!(reason.contains("anvil docs new login"), "{reason}");
    assert!(!reason.contains("orders"), "only what this work changed: {reason}");
    assert_eq!(repo.held(true), None);
}

#[test]
fn a_large_change_of_documented_code_asks_for_its_concept() {
    let repo = Repo::new(true);
    repo.ok(&["tasks", "start", "--id", "T-1", "Rework orders"]);
    repo.edit("src/orders/orders.ts", &login());
    repo.ok(&["tasks", "done", "T-1", "Orders reworked"]);
    let reason = repo.held(false).expect("held");
    assert!(reason.contains("anvil docs refresh shop/orders"), "{reason}");
    repo.ok(&["docs", "refresh", "shop/orders"]);
    assert_eq!(repo.held(true), None);
}

#[test]
fn small_changes_questions_open_tasks_and_the_opt_out_are_never_held() {
    let small = Repo::new(true);
    small.edit("src/login/login.ts", "export const A = 1;\n");
    small.ok(&["tasks", "skip", "tweak"]);
    assert_eq!(small.held(false), None);
    small.hook("user-prompt-submit", json!({ "prompt": "what does login do?" }));
    assert_eq!(small.held(false), None, "a question");

    let parked = Repo::new(true);
    parked.ok(&["tasks", "start", "--id", "T-1", "Add login"]);
    parked.edit("src/login/login.ts", &login());
    parked.ok(&["tasks", "update", "T-1", "Half done", "--status", "blocked"]);
    assert_eq!(parked.held(false), None, "unfinished work is documented when it is done");
    parked.hook("user-prompt-submit", json!({ "prompt": "go on" }));
    parked.ok(&["tasks", "done", "T-1", "Login added"]);
    assert_asks_for_login(parked.held(false));

    let off = Repo::new(true);
    let path = off.root().join(".harness/config.json");
    let mut config: Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("config")).expect("json");
    config["docs"] = json!({ "require_on_stop": false });
    fs::write(&path, config.to_string()).expect("config");
    off.edit("src/login/login.ts", &login());
    off.ok(&["tasks", "skip", "prototype"]);
    assert_eq!(off.held(false), None);
}
