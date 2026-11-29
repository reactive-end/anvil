//! Sequential task ids must stay unique across branches and worktrees of one repository, and a
//! merge must refuse to fuse two different tasks that still got the same id.

use std::fs;
use std::path::Path;
use std::process::Command;

use anvil_tasks::ledger::start_task_as;
use anvil_tasks::merge_driver::resolve_merge;
use anvil_tasks::{TasksIndexFile, build_root_tasks_json};
use tempfile::TempDir;

fn git(repo: &Path, args: &[&str]) {
    let out = Command::new("git").args(args).current_dir(repo).output().expect("run git");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn init_repo() -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["config", "user.email", "t@example.com"]);
    git(root, &["config", "user.name", "t"]);
    fs::write(root.join("README.md"), "demo\n").expect("write");
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "init"]);
    dir
}

#[test]
fn ids_committed_on_another_branch_are_not_reused() {
    let repo = init_repo();
    let root = repo.path();
    git(root, &["checkout", "-q", "-b", "feature"]);
    let on_feature = start_task_as(root, "alice", "feature work").expect("start on feature");
    assert_eq!(on_feature.task_id, "T-001");
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "feature task"]);
    git(root, &["checkout", "-q", "main"]);
    // As in a fresh clone of `main`: drop the ignored leftovers (`progress.md`) of the feature task.
    let leftover = root.join(".harness/tasks/T-001");
    if leftover.exists() {
        fs::remove_dir_all(&leftover).expect("remove leftovers");
    }

    let on_main = start_task_as(root, "bob", "main work").expect("start on main");
    assert_eq!(on_main.task_id, "T-002", "T-001 is taken on `feature`");
}

#[test]
fn uncommitted_tasks_in_another_worktree_are_not_reused() {
    let repo = init_repo();
    let root = repo.path();
    let other = root.join("wt");
    git(root, &["worktree", "add", "-q", "-b", "agent", other.to_str().expect("utf-8 path")]);
    let in_worktree = start_task_as(&other, "agent", "parallel work").expect("start in worktree");
    assert_eq!(in_worktree.task_id, "T-001");

    let here = start_task_as(root, "alice", "main work").expect("start here");
    assert_eq!(here.task_id, "T-002", "the worktree holds T-001");
}

#[test]
fn merging_two_different_tasks_with_one_id_fails_loudly() {
    let left = init_repo();
    let right = init_repo();
    start_task_as(left.path(), "alice", "left work").expect("left");
    std::thread::sleep(std::time::Duration::from_millis(5));
    start_task_as(right.path(), "bob", "right work").expect("right");
    build_root_tasks_json(left.path()).expect("left index");
    build_root_tasks_json(right.path()).expect("right index");
    let read = |root: &Path| -> TasksIndexFile {
        serde_json::from_str(&fs::read_to_string(root.join("tasks.json")).expect("read"))
            .expect("index json")
    };
    assert_eq!(read(left.path()).tasks[0].task_id, read(right.path()).tasks[0].task_id);

    let scratch = TempDir::new().expect("tempdir");
    let base = scratch.path().join("base.json");
    fs::write(&base, "").expect("write base");
    let cur = scratch.path().join("current.json");
    let oth = scratch.path().join("other.json");
    fs::copy(left.path().join("tasks.json"), &cur).expect("copy current");
    fs::copy(right.path().join("tasks.json"), &oth).expect("copy other");
    let err = resolve_merge(&base, &cur, &oth, scratch.path()).expect_err("must refuse");
    assert!(format!("{err:#}").contains("different work"), "{err:#}");
}
