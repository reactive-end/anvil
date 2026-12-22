//! `anvil mem review` on a repository with history: it lists, and changes nothing.

use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

fn run(root: &Path, program: &str, args: &[&str]) -> String {
    let out = Command::new(program)
        .args(args)
        .current_dir(root)
        .env("ANVIL_NO_AUTO_DAEMON", "1")
        .env("NO_COLOR", "1")
        .output()
        .expect("run");
    assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Commits `text` as `src/pay.ts` at a time far enough ahead of the clock to follow the record.
fn commit(root: &Path, text: &str, minutes_ahead: i64) {
    std::fs::create_dir_all(root.join("src")).expect("dir");
    std::fs::write(root.join("src/pay.ts"), text).expect("write");
    run(root, "git", &["add", "src"]);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("clock");
    let at = i64::try_from(now.as_secs()).expect("time") + minutes_ahead * 60;
    let out = Command::new("git")
        .args(["-c", "user.name=ada", "-c", "user.email=ada@example.com", "commit", "-qm", "x"])
        .env("GIT_COMMITTER_DATE", format!("@{at} +0000"))
        .current_dir(root)
        .output()
        .expect("git commit");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn a_record_is_listed_once_its_file_changes_after_the_commit_it_came_with() {
    let anvil = env!("CARGO_BIN_EXE_anvil");
    let dir = TempDir::new().expect("tmp");
    let root = dir.path();
    run(root, "git", &["init", "-q"]);
    std::fs::create_dir_all(root.join(".harness")).expect("harness");
    commit(root, "let a = 1;\n", -60);
    let save = [
        "mem",
        "save",
        "--kind",
        "gotcha",
        "--topic-key",
        "pay/cents",
        "--title",
        "Pay in cents",
        "--what",
        "Amounts are cents",
        "--why",
        "Floats drift",
        "--where",
        "src/pay.ts",
        "--learned",
        "Never divide",
        "--files",
        "src/pay.ts",
    ];
    run(root, anvil, &save);
    commit(root, "let a = 2;\n", 1);
    let review = run(root, anvil, &["mem", "review"]);
    assert!(!review.contains("the code moved on"), "{review}");

    commit(root, "let a = 3;\n", 2);
    let review = run(root, anvil, &["mem", "review"]);
    assert!(review.contains("pay/cents") && review.contains("changed in 1 commit "), "{review}");
    let json = run(root, anvil, &["mem", "review", "--json"]);
    let parsed: serde_json::Value = serde_json::from_str(&json).expect("json");
    assert_eq!(parsed["left_behind"][0]["commits"], 1, "{json}");
    let kept = run(root, anvil, &["mem", "get", "pay/cents"]);
    assert!(kept.contains("Amounts are cents"), "{kept}");
}
