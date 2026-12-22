//! What `anvil check` says about failed tests: broken by the change, failing since before it, or
//! unstable. Runs `node --test`; without Node there is nothing to judge.

use std::fs;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

const PRICE: &str = "exports.total = (a, b) => a + b;\n";
/// Fails until `flip` exists, and creates it: it passes when run again.
const UNSTABLE: &str = "const test = require('node:test');\nconst fs = require('node:fs');\nconst assert = require('node:assert');\nconst { total } = require('../src/price.js');\ntest('settles', () => {\n  const seen = fs.existsSync('.harness/.state/flip');\n  fs.writeFileSync('.harness/.state/flip', '');\n  assert.ok(seen && total(1, 1) === 2, 'not settled yet');\n});\n";

fn has_node() -> bool {
    Command::new("node").arg("--version").output().is_ok_and(|out| out.status.success())
}

fn git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("git").args(args).current_dir(root).output().expect("git");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    fs::write(path, content).expect("write");
}

fn price_test(expected: u32) -> String {
    format!(
        "const test = require('node:test');\nconst assert = require('node:assert');\nconst {{ total }} = require('../src/price.js');\ntest('adds', () => assert.strictEqual(total(1, 1), {expected}));\n"
    )
}

/// A committed Node project whose only test is `test`.
fn repo(test: &str) -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path();
    git(root, &["init", "-q"]);
    git(root, &["config", "user.email", "test@example.com"]);
    git(root, &["config", "user.name", "test"]);
    write(root, "package.json", "{\"name\":\"shop\",\"scripts\":{\"test\":\"node --test\"}}\n");
    write(root, "src/price.js", PRICE);
    write(root, "test/price.test.js", test);
    write(root, ".gitignore", ".harness/\n");
    fs::create_dir_all(root.join(".harness/.state")).expect("harness");
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "base"]);
    dir
}

fn check(root: &Path, args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_anvil"))
        .args(["check", "--tier", "1"])
        .args(args)
        .current_dir(root)
        .env("ANVIL_NO_AUTO_DAEMON", "1")
        .env("NO_COLOR", "1")
        .output()
        .expect("anvil check");
    let text = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
    (out.status.success(), text.into_owned())
}

#[test]
fn a_test_that_the_change_breaks_and_one_that_failed_before_are_told_apart() {
    if !has_node() {
        return;
    }
    let broken = repo(&price_test(2));
    write(broken.path(), "src/price.js", "exports.total = (a, b) => a * b;\n");
    let (passed, text) = check(broken.path(), &[]);
    assert!(!passed && text.contains("test/price.test.js fails again on its own"), "{text}");
    assert!(text.contains("--against-base"), "the way to learn more is offered: {text}");
    let (passed, text) = check(broken.path(), &["--against-base"]);
    assert!(!passed && text.contains("passes on HEAD: this change breaks it"), "{text}");

    let old = repo(&price_test(3));
    write(old.path(), "src/price.js", "exports.total = (a, b) => b + a;\n");
    let (passed, text) = check(old.path(), &["--against-base"]);
    assert!(text.contains("already fails on HEAD, with the same error"), "{text}");
    assert!(!passed, "failing before the change is no pass: {text}");
    let left = git(old.path(), &["worktree", "list"]);
    assert_eq!(left.lines().count(), 1, "the checkout is removed: {left}");
}

#[test]
fn an_unstable_test_is_named_and_excused_only_once_it_was_unstable_before() {
    if !has_node() {
        return;
    }
    let repo = repo(UNSTABLE);
    let root = repo.path();
    write(root, "src/price.js", "exports.total = (a, b) => b + a;\n");
    let (passed, text) = check(root, &[]);
    assert!(!passed && text.contains("it is unstable"), "first seen, it still counts: {text}");

    fs::remove_file(root.join(".harness/.state/flip")).expect("reset");
    write(root, "src/price.js", "exports.total = (a, b) => 0 + a + b;\n");
    let (passed, text) = check(root, &[]);
    assert!(passed && text.contains("was unstable before this change"), "{text}");
}
