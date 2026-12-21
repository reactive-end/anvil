//! `anvil issue`: an agent's report about Anvil is sanitized, queued, filed once with `gh`, and
//! announced to the next session.

use std::path::Path;
use std::process::{Command, Output, Stdio};

use tempfile::TempDir;

fn anvil(root: &Path, home: &Path, args: &[&str], gh: Option<&Path>) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_anvil"));
    cmd.args(args)
        .current_dir(root)
        .env("ANVIL_HOME", home)
        .env("NO_COLOR", "1")
        .env("ANVIL_NO_AUTO_DAEMON", "1")
        .env("ANVIL_NO_UPDATE", "1")
        .env("ANVIL_LANG", "en")
        .env_remove("CI")
        .stdin(Stdio::null());
    if let Some(gh) = gh {
        cmd.env("ANVIL_GH", gh);
    }
    cmd.output().expect("run anvil")
}

fn ok(root: &Path, home: &Path, args: &[&str], gh: Option<&Path>) -> String {
    let out = anvil(root, home, args, gh);
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(out.status.success(), "anvil {args:?}: {text}{}", String::from_utf8_lossy(&out.stderr));
    text
}

/// A Vite project in a folder named like a client's.
fn vite_project(parent: &Path) -> std::path::PathBuf {
    let root = parent.join("acmecorp").join("santander-portal");
    std::fs::create_dir_all(root.join(".harness")).expect("mkdir");
    std::fs::write(root.join(".harness/config.json"), r#"{"version":1,"stacks":["vite"]}"#)
        .expect("config");
    root
}

fn report(root: &Path, home: &Path) -> String {
    let what = format!(
        "anvil check flags {}/index.html as a root file; contact ana@acmecorp.cl",
        root.display()
    );
    ok(
        root,
        home,
        &[
            "issue",
            "report",
            "--kind",
            "false_positive",
            "--component",
            "root-hygiene",
            "--title",
            "Vite root files flagged by root hygiene",
            "--what-happened",
            &what,
            "--expected",
            "index.html and vite.config.ts are allowed in a Vite project",
            "--step",
            "npm create vite@latest app -- --template react-ts",
            "--step",
            "anvil init && anvil check",
            "--evidence",
            "Root-level file `index.html` is not in `.harness/config.json` root_allowlist",
        ],
        None,
    )
}

#[test]
fn a_report_is_sanitized_queued_once_and_previewed() {
    let tmp = TempDir::new().expect("tmp");
    let home = tmp.path().join("home");
    let root = vite_project(tmp.path());

    let first = report(&root, &home);
    assert!(first.contains("queued; the user files it with `anvil issue send`"), "{first}");
    let again = report(&root, &home);
    assert!(again.contains("already queued") && again.contains("2 times"), "{again}");

    let preview = ok(&root, &home, &["issue", "send", "--dry-run"], None);
    assert!(preview.contains("would file on reactive-end/anvil"), "{preview}");
    assert!(preview.contains("[auto] false positive in root-hygiene"), "{preview}");
    assert!(preview.contains("Project stacks: vite"), "{preview}");
    for leaked in ["santander", "acmecorp", "ana@", "home"] {
        assert!(!preview.contains(leaked), "{leaked} leaked:\n{preview}");
    }
    assert!(preview.contains("<repo>/index.html"), "{preview}");
    let list = ok(&root, &home, &["issue", "list"], None);
    assert!(list.contains("pending (1)"), "{list}");
}

#[test]
fn reporting_can_be_turned_off() {
    let tmp = TempDir::new().expect("tmp");
    let home = tmp.path().join("home");
    let root = vite_project(tmp.path());
    ok(&root, &home, &["issue", "mode", "off"], None);
    let out = report(&root, &home);
    assert!(out.contains("issue reporting is off"), "{out}");
    let list = ok(&root, &home, &["issue", "list"], None);
    assert!(list.contains("pending (0)"), "{list}");
}

/// A fake `gh` that answers `issue list` with `$GH_LIST` and records every call.
#[cfg(unix)]
fn fake_gh(dir: &Path, list_answer: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join("gh");
    let script = format!(
        "#!/bin/sh\necho \"$@\" >> \"{log}\"\ncase \"$2\" in\n  list) echo '{list_answer}' ;;\n  \
         create) echo https://github.com/reactive-end/anvil/issues/99 ;;\n  comment) echo ok ;;\nesac\n",
        log = dir.join("gh.log").display()
    );
    std::fs::write(&path, script).expect("fake gh");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    path
}

#[cfg(unix)]
#[test]
fn send_files_a_new_issue_once_and_the_next_session_hears_about_it() {
    let tmp = TempDir::new().expect("tmp");
    let home = tmp.path().join("home");
    let root = vite_project(tmp.path());
    let gh = fake_gh(tmp.path(), "[]");
    report(&root, &home);

    let sent = ok(&root, &home, &["issue", "send"], Some(&gh));
    assert!(sent.contains("filed https://github.com/reactive-end/anvil/issues/99"), "{sent}");
    let log = std::fs::read_to_string(tmp.path().join("gh.log")).expect("log");
    assert!(log.contains("issue create --repo reactive-end/anvil"), "{log}");
    assert!(log.contains("--label auto-report"), "{log}");
    assert!(!log.contains("santander"), "{log}");

    let nothing = ok(&root, &home, &["issue", "send"], Some(&gh));
    assert!(nothing.contains("no pending issue reports"), "{nothing}");
    let again = report(&root, &home);
    assert!(again.contains("already filed for this version"), "{again}");
}

#[cfg(unix)]
#[test]
fn a_defect_already_on_github_gets_a_comment_not_a_second_issue() {
    let tmp = TempDir::new().expect("tmp");
    let home = tmp.path().join("home");
    let root = vite_project(tmp.path());
    let existing = r#"[{"number":12,"url":"https://github.com/reactive-end/anvil/issues/12"}]"#;
    let gh = fake_gh(tmp.path(), existing);
    report(&root, &home);

    let sent = ok(&root, &home, &["issue", "send"], Some(&gh));
    assert!(
        sent.contains("commented on https://github.com/reactive-end/anvil/issues/12"),
        "{sent}"
    );
    let log = std::fs::read_to_string(tmp.path().join("gh.log")).expect("log");
    assert!(log.contains("issue comment 12"), "{log}");
    assert!(!log.contains("issue create"), "{log}");
}
