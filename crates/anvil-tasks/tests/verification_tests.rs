//! A recorded check holds only for the command and the content it judged.

use std::fs;
use std::path::Path;
use std::process::Command;

use anvil_tasks::verification::{CheckState, check_state, close_hint, record_run, run_evidence};
use anvil_tasks::{
    ProgressUpdate, TaskStatus, activate_task_from_meta, read_single_task, record_task_progress,
    start_task_in_group,
};
use tempfile::TempDir;

const CHECK: &str = "cargo test -p billing";

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

/// A repository with a started task that carries [`CHECK`] and one edited file.
fn repo_with_task() -> (TempDir, String) {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    git(root, &["init", "-qb", "main"]);
    git(root, &["config", "user.name", "Ana"]);
    git(root, &["config", "user.email", "ana@example.com"]);
    fs::write(root.join("kept.rs"), "fn kept() {}\n").unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "base"]);
    let meta = start_task_in_group(root, "ana", "Round the totals", None, None).unwrap();
    activate_task_from_meta(root, &meta).unwrap();
    update(root, &meta.task_id, TaskStatus::InProgress, Some(CHECK), None).unwrap();
    fs::write(root.join("total.rs"), "fn total() {}\n").unwrap();
    (tmp, meta.task_id)
}

fn update(
    root: &Path,
    id: &str,
    status: TaskStatus,
    verify: Option<&str>,
    evidence: Option<&str>,
) -> anyhow::Result<()> {
    let update = ProgressUpdate {
        status,
        summary: "Rounded",
        verify,
        evidence,
        ..ProgressUpdate::default()
    };
    record_task_progress(root, id, "ana", update).map(|_| ())
}

fn state(root: &Path, id: &str) -> CheckState {
    check_state(root, &read_single_task(root, id).unwrap())
}

#[test]
fn a_pass_holds_until_the_code_changes() {
    let (tmp, id) = repo_with_task();
    let root = tmp.path();
    assert_eq!(state(root, &id), CheckState::NotPassed);
    record_run(root, &id, CHECK, true).unwrap();
    assert_eq!(state(root, &id), CheckState::Holds);

    fs::write(root.join("NOTES.md"), "written last\n").unwrap();
    assert_eq!(state(root, &id), CheckState::Holds, "prose needs no new run");

    fs::write(root.join("total.rs"), "fn total() { broken\n").unwrap();
    let CheckState::Outdated(why) = state(root, &id) else { panic!("{:?}", state(root, &id)) };
    assert!(why.contains("total.rs"), "{why}");

    record_run(root, &id, CHECK, false).unwrap();
    assert_eq!(state(root, &id), CheckState::NotPassed, "the last run counts, not the best one");
}

#[test]
fn a_file_added_or_reverted_after_the_pass_outdates_it() {
    let (tmp, id) = repo_with_task();
    let root = tmp.path();
    fs::write(root.join("kept.rs"), "fn kept() { fixed() }\n").unwrap();
    record_run(root, &id, CHECK, true).unwrap();
    git(root, &["checkout", "--", "kept.rs"]);
    assert!(matches!(state(root, &id), CheckState::Outdated(why) if why.contains("kept.rs")));

    record_run(root, &id, CHECK, true).unwrap();
    fs::write(root.join("late.rs"), "fn late() {}\n").unwrap();
    assert!(matches!(state(root, &id), CheckState::Outdated(why) if why.contains("late.rs")));
}

#[test]
fn an_easier_command_does_not_inherit_the_pass() {
    let (tmp, id) = repo_with_task();
    let root = tmp.path();
    record_run(root, &id, "true", true).unwrap();
    assert!(matches!(state(root, &id), CheckState::Outdated(why) if why.contains("`true`")));
    let err = update(root, &id, TaskStatus::Done, Some("exit 0"), None).unwrap_err().to_string();
    assert!(err.contains("exit 0"), "{err}");
}

#[test]
fn closing_needs_a_pass_that_holds_or_the_callers_own_evidence() {
    let (tmp, id) = repo_with_task();
    let root = tmp.path();
    let err = update(root, &id, TaskStatus::Done, None, None).unwrap_err().to_string();
    assert!(err.contains("has not passed") && err.contains("tasks verify"), "{err}");

    record_run(root, &id, CHECK, true).unwrap();
    fs::write(root.join("total.rs"), "fn total() { broken\n").unwrap();
    let err = update(root, &id, TaskStatus::Done, None, None).unwrap_err().to_string();
    assert!(err.contains("total.rs changed after it passed"), "{err}");
    let task = read_single_task(root, &id).unwrap();
    assert_eq!(task.status, TaskStatus::InProgress);

    update(root, &id, TaskStatus::Done, None, Some("read the diff")).unwrap();
    let task = read_single_task(root, &id).unwrap();
    assert_eq!(task.status, TaskStatus::Done);
    let evidence = task.evidence.clone().unwrap();
    assert!(evidence.starts_with("read the diff [its last pass is outdated"), "{evidence}");
    assert!(close_hint(root, &task).unwrap().contains("outdated check"));

    record_run(root, &id, CHECK, true).unwrap();
    update(root, &id, TaskStatus::Done, None, None).unwrap();
    assert_eq!(close_hint(root, &read_single_task(root, &id).unwrap()), None);
}

#[test]
fn a_pass_recorded_by_another_clone_counts_and_a_damaged_run_file_does_not() {
    let (tmp, id) = repo_with_task();
    let root = tmp.path();
    fs::create_dir_all(root.join(".harness/.state")).unwrap();
    fs::write(root.join(".harness/.state/verify_runs.json"), "{ not json").unwrap();
    assert_eq!(state(root, &id), CheckState::NotPassed);
    let ran = run_evidence(0, "PASS");
    update(root, &id, TaskStatus::InProgress, None, Some(&ran)).unwrap();
    assert_eq!(state(root, &id), CheckState::Holds);
}
