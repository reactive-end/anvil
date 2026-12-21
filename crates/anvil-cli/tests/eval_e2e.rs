//! `anvil eval` end to end: the built-in cases pass on this build, a project case that fails makes
//! the run fail, and a baseline the footprint has outgrown is reported as a regression.

use std::path::Path;
use std::process::{Command, Output};

use serde_json::{Value, json};
use tempfile::TempDir;

fn run(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_anvil"))
        .args(args)
        .current_dir(root)
        .env("ANVIL_NO_AUTO_DAEMON", "1")
        .env("NO_COLOR", "1")
        .output()
        .expect("anvil")
}

fn project() -> TempDir {
    let dir = TempDir::new().expect("dir");
    let git = Command::new("git").args(["init", "-q"]).current_dir(dir.path()).output();
    assert!(git.expect("git").status.success());
    let init = run(
        dir.path(),
        &["init", "--adapter", "claude", "--sonar", "no", "--architecture", "none"],
    );
    assert!(init.status.success());
    dir
}

fn report(out: &Output) -> Value {
    serde_json::from_str(String::from_utf8_lossy(&out.stdout).trim()).expect("eval JSON")
}

#[test]
fn builtin_cases_pass_and_a_failing_project_case_fails_the_run() {
    let repo = project();
    let ok = run(repo.path(), &["eval", "run", "--json"]);
    let first = report(&ok);
    assert!(ok.status.success(), "{first}");
    assert_eq!(first["failed"], 0);
    assert!(first["builtin_cases"].as_u64().unwrap() >= 40);
    let names = first["cases"].to_string();
    for gate in ["not a pass", "cannot end twice", "saved memory", "not UTF-8"] {
        assert!(names.contains(gate), "no gate about `{gate}`: {names}");
    }

    let evals = repo.path().join(".harness/evals");
    std::fs::create_dir_all(&evals).expect("dir");
    let cases = json!({ "cases": [
        { "name": "status must be refused (wrong on purpose)", "event": "PreToolUse",
          "tool": "Bash", "input": { "command": "git status" }, "expect": "deny" }
    ]});
    std::fs::write(evals.join("team.json"), cases.to_string()).expect("cases");
    let bad = run(repo.path(), &["eval", "run", "--json"]);
    assert_eq!(bad.status.code(), Some(1));
    assert_eq!(report(&bad)["failed"], 1);
}

#[test]
fn a_footprint_above_the_baseline_is_a_regression() {
    let repo = project();
    assert!(run(repo.path(), &["eval", "run", "--update-baseline"]).status.success());
    let path = repo.path().join(".harness/evals/baseline.json");
    let mut baseline: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("baseline")).expect("json");
    baseline["metrics"]["mcp_tools"] = json!(1000);
    std::fs::write(&path, baseline.to_string()).expect("write");
    let out = run(repo.path(), &["eval", "run", "--json"]);
    assert_eq!(out.status.code(), Some(1));
    let regressed: Vec<Value> = report(&out)["footprint"]
        .as_array()
        .expect("footprint")
        .iter()
        .filter(|c| c["regressed"] == true)
        .cloned()
        .collect();
    assert_eq!(regressed.len(), 1);
    assert_eq!(regressed[0]["metric"], "mcp_tools");
}
