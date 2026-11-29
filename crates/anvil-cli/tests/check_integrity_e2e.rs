//! E2E tests for what `anvil check` may conclude: no verdict without git, and `--staged` judges
//! the content a commit records rather than the working tree.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use tempfile::TempDir;

const HATCH: &str = "export const x = 1;\n// @ts-ignore\nexport const y: number = x;\n";
const CLEAN: &str = "export const x = 1;\nexport const y: number = x;\n";

fn anvil(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_anvil"))
        .args(args)
        .current_dir(cwd)
        .env("NO_COLOR", "1")
        .env("ANVIL_NO_AUTO_DAEMON", "1")
        .env("ANVIL_HOME", cwd.join(".anvil-home"))
        .output()
        .expect("run anvil")
}

fn git(cwd: &Path, args: &[&str]) {
    let out = Command::new("git").args(args).current_dir(cwd).output().expect("run git");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn text(out: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))
}

fn init_repo() -> TempDir {
    let dir = TempDir::new().unwrap();
    git(dir.path(), &["init", "-q"]);
    fs::write(dir.path().join("package.json"), r#"{"name":"demo","version":"1.0.0"}"#).unwrap();
    let out = anvil(dir.path(), &["init"]);
    assert!(out.status.success(), "{}", text(&out));
    dir
}

#[test]
fn check_without_git_fails_instead_of_passing() {
    let dir = TempDir::new().unwrap();
    fs::create_dir_all(dir.path().join(".harness")).unwrap();
    fs::write(dir.path().join(".harness/config.json"), "{}").unwrap();
    fs::write(dir.path().join("a.ts"), HATCH).unwrap();
    let out = anvil(dir.path(), &["check"]);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(text(&out).contains("nothing was verified"), "{}", text(&out));
    assert!(!text(&out).contains("PASS"), "{}", text(&out));
}

#[test]
fn staged_check_judges_the_index_not_the_working_tree() {
    let repo = init_repo();
    let root = repo.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/a.ts"), HATCH).unwrap();
    git(root, &["add", "src/a.ts"]);
    fs::write(root.join("src/a.ts"), CLEAN).unwrap();
    let staged_hatch = anvil(root, &["check", "--staged", "--tier", "0"]);
    assert_eq!(staged_hatch.status.code(), Some(1), "{}", text(&staged_hatch));
    assert!(text(&staged_hatch).contains("ts-ignore"), "{}", text(&staged_hatch));

    git(root, &["add", "src/a.ts"]);
    fs::write(root.join("src/a.ts"), HATCH).unwrap();
    let staged_clean = anvil(root, &["check", "--staged", "--tier", "0"]);
    assert!(staged_clean.status.success(), "{}", text(&staged_clean));
}
