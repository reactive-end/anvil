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

/// A repository whose `main` has one clean file and a test, with a `feature` branch checked out.
fn branched_repo() -> TempDir {
    let repo = init_repo();
    let root = repo.path();
    git(root, &["config", "user.name", "Anvil Test"]);
    git(root, &["config", "user.email", "test@anvil.local"]);
    // The commits below stand for a clone without hooks: a cloud thread, or a teammate's machine.
    git(root, &["config", "core.hooksPath", "no-hooks"]);
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/a.ts"), CLEAN).unwrap();
    fs::write(root.join("src/a.test.ts"), "test('x', () => {\n  expect(1).toBe(1);\n});\n")
        .unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "base"]);
    git(root, &["branch", "-M", "main"]);
    git(root, &["checkout", "-qb", "feature"]);
    repo
}

fn commit_all(root: &Path) {
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "change"]);
}

#[test]
fn base_check_finds_what_a_branch_already_committed() {
    let repo = branched_repo();
    let root = repo.path();
    fs::write(root.join("src/a.ts"), HATCH).unwrap();
    commit_all(root);

    let plain = anvil(root, &["check", "--tier", "0"]);
    assert!(plain.status.success(), "{}", text(&plain));
    assert!(text(&plain).contains("--base <ref>"), "{}", text(&plain));

    let based = anvil(root, &["check", "--base", "main", "--tier", "0"]);
    assert_eq!(based.status.code(), Some(1), "{}", text(&based));
    assert!(text(&based).contains("ts-ignore"), "{}", text(&based));
}

#[test]
fn base_check_leaves_what_main_did_meanwhile_alone() {
    let repo = branched_repo();
    let root = repo.path();
    fs::write(root.join("src/b.ts"), CLEAN).unwrap();
    commit_all(root);
    git(root, &["checkout", "-q", "main"]);
    fs::write(root.join("src/a.ts"), HATCH).unwrap();
    commit_all(root);
    git(root, &["checkout", "-q", "feature"]);

    let based = anvil(root, &["check", "--base", "main", "--tier", "0"]);
    assert!(based.status.success(), "{}", text(&based));
    assert!(text(&based).contains("changed=1"), "{}", text(&based));
}

#[test]
fn base_check_sees_a_weakened_test_and_an_edited_judge() {
    let repo = branched_repo();
    let root = repo.path();
    fs::write(root.join("src/a.test.ts"), "test.skip('x', () => {\n  expect(1).toBe(1);\n});\n")
        .unwrap();
    fs::create_dir_all(root.join(".github/workflows")).unwrap();
    fs::write(root.join(".github/workflows/ci.yml"), "name: ci\n").unwrap();
    commit_all(root);

    let based = anvil(root, &["check", "--base", "main", "--tier", "0"]);
    assert_eq!(based.status.code(), Some(1), "{}", text(&based));
    assert!(text(&based).contains("no-test-tampering"), "{}", text(&based));
    assert!(text(&based).contains("a person must review that part: .github/workflows/ci.yml"));
}

#[test]
fn base_check_fails_when_the_ref_is_not_in_the_clone() {
    let repo = branched_repo();
    for reference in ["origin/main", "--output=x"] {
        let out = anvil(repo.path(), &["check", &format!("--base={reference}")]);
        assert_eq!(out.status.code(), Some(1), "{}", text(&out));
        assert!(text(&out).contains("nothing was verified"), "{}", text(&out));
        assert!(!text(&out).contains("PASS"), "{}", text(&out));
    }
}
