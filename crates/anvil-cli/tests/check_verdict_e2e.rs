//! What `anvil check` answers when it could not look at a change: never a plain PASS.

use std::fs;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

/// Folder names no real tool lives in, so `PATH` offers git and nothing else to the check.
fn path_without_node_tools() -> std::ffi::OsString {
    let dirs = std::env::var_os("PATH").unwrap_or_default();
    let tools = ["tsc", "tsgo", "vue-tsc", "vitest", "jest", "pytest", "mypy", "pyright"];
    let clean = std::env::split_paths(&dirs).filter(|dir| {
        !tools
            .iter()
            .any(|t| ["", ".cmd", ".exe"].iter().any(|e| dir.join(format!("{t}{e}")).is_file()))
    });
    std::env::join_paths(clean).expect("join PATH")
}

fn git(root: &Path, args: &[&str]) {
    let out = Command::new("git").args(args).current_dir(root).output().expect("git");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn write(root: &Path, rel: &str, content: &[u8]) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    fs::write(path, content).expect("write");
}

/// A committed repository with `files`, initialised for Anvil.
fn repo(files: &[(&str, &str)]) -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path();
    git(root, &["init", "-q"]);
    git(root, &["config", "user.email", "test@example.com"]);
    git(root, &["config", "user.name", "test"]);
    for (rel, content) in files {
        write(root, rel, content.as_bytes());
    }
    fs::create_dir_all(root.join(".harness/.state")).expect("harness");
    write(root, ".gitignore", b".harness/\n");
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "base"]);
    dir
}

/// Runs `anvil check` and returns whether it exited with success, and what it printed.
fn check(root: &Path, args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_anvil"))
        .arg("check")
        .args(args)
        .current_dir(root)
        .env("PATH", path_without_node_tools())
        .env("ANVIL_NO_AUTO_DAEMON", "1")
        .env("NO_COLOR", "1")
        .output()
        .expect("anvil check");
    let text = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
    (out.status.success(), text.into_owned())
}

const PACKAGE: &str =
    r#"{"name":"x","scripts":{"test":"vitest"},"devDependencies":{"typescript":"5","vitest":"1"}}"#;

#[test]
fn a_missing_typechecker_or_runner_of_the_project_is_not_a_pass() {
    let dir = repo(&[
        ("package.json", PACKAGE),
        ("tsconfig.json", "{}"),
        ("src/a.ts", "export function add(a: number): number {\n  return a;\n}\n"),
        (
            "src/a.test.ts",
            "import { add } from './a';\ntest('a', () => { expect(add(1)).toBe(1); });\n",
        ),
    ]);
    let broken = b"export function add(a: number): number {\n  return 'x' + missing(a);\n}\n";
    write(dir.path(), "src/a.ts", broken);

    let (passed, text) = check(dir.path(), &[]);
    assert!(!passed && text.contains("NOT VERIFIED") && !text.contains("PASS"), "{text}");
    assert!(text.contains("tsc, vitest/jest"), "{text}");

    let (accepted, text) = check(dir.path(), &["--allow-unverified"]);
    assert!(accepted && text.contains("Tier 0 rules only"), "{text}");
}

#[test]
fn a_project_without_typechecker_or_tests_passes_and_says_what_was_checked() {
    let dir = repo(&[("src/a.js", "export const a = 1;\n")]);
    write(dir.path(), "src/a.js", b"export const a = 2;\n");
    let (passed, text) = check(dir.path(), &[]);
    assert!(passed && text.contains("Tier 0 rules only"), "{text}");
}

#[test]
fn legacy_encodings_are_checked_and_oversized_sources_are_announced() {
    let dir = repo(&[("src/a.js", "export const a = 1;\n")]);
    write(dir.path(), "src/b.ts", b"// caf\xe9\n// @ts-ignore\nexport const y: number = 's';\n");
    let (passed, text) = check(dir.path(), &["--tier", "0"]);
    assert!(!passed && text.contains("[no-escape-hatches]"), "{text}");

    let mut large = b"export const big = 1;\n".to_vec();
    large.resize(2 * 1024 * 1024 + 1, b'\n');
    write(dir.path(), "src/b.ts", &large);
    let (_, text) = check(dir.path(), &["--tier", "0"]);
    assert!(text.contains("src/b.ts is larger than 2 MB"), "{text}");
}
