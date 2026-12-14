//! Project isolation end to end: a session in one repository is asked about (or refused) reading a
//! sibling project, through file tools and the shell, and cannot park a repository fact in the
//! global memory every other repository reads.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};
use tempfile::TempDir;

/// `<base>/shop` (initialised) next to `<base>/billing`, with a home and a temporary folder of
/// their own so neither repository counts as the machine's temp.
struct Layout {
    base: TempDir,
}

/// Outside every folder the boundary opens to all sessions: the binary also opens `/tmp` and
/// `/var/tmp` on Linux and macOS, so the projects go in the home folder there; the OS temp folder
/// is overridden per test.
fn base_dir() -> TempDir {
    if cfg!(unix)
        && let Some(home) = std::env::var_os("HOME")
    {
        return TempDir::new_in(home).expect("base");
    }
    TempDir::new().expect("base")
}

impl Layout {
    fn new() -> Self {
        let layout = Self { base: base_dir() };
        for dir in ["shop/src", "billing/src", "home", "tmp"] {
            std::fs::create_dir_all(layout.base.path().join(dir)).expect("mkdir");
        }
        std::fs::write(layout.shop().join("src/app.ts"), "export const app = 1;\n").unwrap();
        std::fs::write(layout.billing().join("src/login.ts"), "export const login = 1;\n").unwrap();
        let out = layout
            .run(&["init", "--adapter", "claude", "--sonar", "no", "--architecture", "none"], None);
        assert!(out.status.success(), "init: {}", String::from_utf8_lossy(&out.stderr));
        layout
    }

    fn shop(&self) -> PathBuf {
        self.base.path().join("shop")
    }

    fn billing(&self) -> PathBuf {
        self.base.path().join("billing")
    }

    fn run(&self, args: &[&str], stdin: Option<&str>) -> Output {
        let home = self.base.path().join("home");
        let tmp = self.base.path().join("tmp");
        let mut child = Command::new(env!("CARGO_BIN_EXE_anvil"))
            .args(args)
            .current_dir(self.shop())
            .env("ANVIL_HOME", home.join(".anvil"))
            .env("HOME", &home)
            .env("USERPROFILE", &home)
            .env("TMP", &tmp)
            .env("TEMP", &tmp)
            .env("TMPDIR", &tmp)
            .env("NO_COLOR", "1")
            .env("ANVIL_NO_AUTO_DAEMON", "1")
            .env("ANVIL_LANG", "en")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn anvil");
        if let (Some(text), Some(mut pipe)) = (stdin, child.stdin.take()) {
            use std::io::Write as _;
            pipe.write_all(text.as_bytes()).expect("stdin");
        }
        child.wait_with_output().expect("wait")
    }

    fn pre_tool(&self, tool: &str, tool_input: Value) -> (Option<String>, String) {
        let payload = json!({
            "session_id": "iso",
            "cwd": self.shop().to_string_lossy(),
            "tool_name": tool,
            "tool_input": tool_input,
        });
        let out =
            self.run(&["hook", "PreToolUse", "--adapter", "claude"], Some(&payload.to_string()));
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let parsed: Value = serde_json::from_str(text.trim()).unwrap_or(json!({}));
        let specific = &parsed["hookSpecificOutput"];
        (
            specific["permissionDecision"].as_str().map(str::to_owned),
            specific["permissionDecisionReason"].as_str().unwrap_or_default().to_owned(),
        )
    }
}

fn path(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

#[test]
fn reading_a_sibling_project_needs_the_user() {
    let layout = Layout::new();
    let login = layout.billing().join("src/login.ts");
    for (tool, input) in [
        ("Read", json!({ "file_path": path(&login) })),
        ("Grep", json!({ "pattern": "login", "path": "../billing" })),
        ("Bash", json!({ "command": "cat ../billing/src/login.ts" })),
        ("Bash", json!({ "command": "ls ../billing/src" })),
    ] {
        let (decision, reason) = layout.pre_tool(tool, input.clone());
        assert!(
            matches!(decision.as_deref(), Some("ask" | "deny")),
            "{tool} {input}: {decision:?}"
        );
        assert!(reason.starts_with("Isolation:"), "{reason}");
    }
    let (decision, _) =
        layout.pre_tool("Read", json!({ "file_path": path(&layout.shop().join("src/app.ts")) }));
    assert_eq!(decision, None, "inside the project");
    let (decision, _) = layout.pre_tool("Bash", json!({ "command": "cat src/app.ts | head -1" }));
    assert_eq!(decision, None);
}

/// A hook routes a call on a file to the initialized repository holding it (umbrella workspaces):
/// a sibling that runs Anvil too must still be judged from the session's repository.
#[test]
fn a_sibling_project_that_runs_anvil_too_is_still_outside() {
    let layout = Layout::new();
    let harness = layout.billing().join(".harness");
    std::fs::create_dir_all(&harness).expect("mkdir");
    std::fs::write(harness.join("config.json"), "{}\n").expect("config");
    let login = layout.billing().join("src/login.ts");
    for (tool, input) in [
        ("Read", json!({ "file_path": path(&login) })),
        ("Grep", json!({ "pattern": "login", "path": path(&layout.billing()) })),
    ] {
        let (decision, reason) = layout.pre_tool(tool, input.clone());
        assert!(
            matches!(decision.as_deref(), Some("ask" | "deny")),
            "{tool} {input}: {decision:?}"
        );
        assert!(reason.starts_with("Isolation:"), "{reason}");
    }
}

#[test]
fn a_repository_fact_is_not_saved_to_the_global_memory() {
    let layout = Layout::new();
    let out = layout.run(
        &[
            "mem",
            "save",
            "--global",
            "--kind",
            "gotcha",
            "--title",
            "login flow",
            "--what",
            "The login validates the JWT twice",
            "--why",
            "y",
            "--where",
            "src/auth.ts",
            "--learned",
            "l",
            "--files",
            "src/app.ts",
        ],
        None,
    );
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{text}{}", String::from_utf8_lossy(&out.stderr));
    assert!(text.contains("note: Saved to this repository's memory"), "{text}");
    assert!(
        std::fs::read_dir(layout.shop().join(".harness/memory/chunks"))
            .is_ok_and(|mut d| d.next().is_some()),
        "kept in the repository's chunks"
    );
    assert!(!layout.base.path().join("home/.anvil/memory/chunks").exists(), "no global chunk");
}
