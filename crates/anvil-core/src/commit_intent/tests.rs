use std::fs;

use super::*;

fn git(root: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(root)
        .output()
        .expect("git");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// A repository with `count` committed files under `gen/data/`, each with its own content.
fn repo(count: usize) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("repo");
    let root = dir.path();
    git(root, &["init", "-q"]);
    fs::create_dir_all(root.join("gen/data")).expect("mkdir");
    for i in 0..count {
        fs::write(root.join(format!("gen/data/file{i}.txt")), format!("content {i}\n").repeat(5))
            .expect("write");
    }
    fs::write(root.join("app.txt"), "app\n").expect("write");
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "base"]);
    dir
}

fn finding(root: &Path, staging: Staging, message: &str) -> Option<String> {
    let removal = pending_removal(root, staging).expect("removal");
    unexplained(&removal, message, &CommitIntentConfig::default())
}

#[test]
fn files_untracked_by_accident_must_be_stated() {
    let dir = repo(30);
    let root = dir.path();
    git(root, &["rm", "-r", "-q", "--cached", "gen"]);
    fs::write(root.join("app.txt"), "app 2\n").expect("write");
    git(root, &["add", "app.txt"]);

    let found = finding(root, Staging::Index, "test(app): cover the parser").expect("stopped");
    assert!(found.contains("removes 30 files"), "{found}");
    assert!(found.contains("`gen/data/` (30)") && found.contains("still on disk"), "{found}");
    assert!(found.contains("`Removes: 30 files`"), "{found}");
    assert_eq!(finding(root, Staging::Index, "chore: stop tracking 30 generated files"), None);
    // `git add -A` puts them back, since nothing ignores them.
    assert_eq!(finding(root, Staging::All, "test(app): cover the parser"), None);
}

#[test]
fn a_few_files_untracked_need_the_ignore_rule_or_the_number() {
    let dir = repo(6);
    let root = dir.path();
    git(root, &["rm", "-r", "-q", "--cached", "gen"]);
    assert!(finding(root, Staging::Index, "fix: typo").is_some());
    fs::write(root.join(".gitignore"), "gen/\n").expect("write");
    assert!(finding(root, Staging::Index, "fix: typo").is_some(), "the rule is not staged");
    assert_eq!(finding(root, Staging::All, "chore: ignore generated files"), None);
    git(root, &["add", ".gitignore"]);
    assert_eq!(finding(root, Staging::Index, "chore: ignore generated files"), None);
}

#[test]
fn deleting_many_files_must_be_stated_and_a_few_need_not() {
    let dir = repo(25);
    let root = dir.path();
    fs::remove_file(root.join("gen/data/file0.txt")).expect("rm");
    assert_eq!(finding(root, Staging::Tracked, "fix: typo"), None);
    fs::remove_dir_all(root.join("gen")).expect("rm");
    assert_eq!(finding(root, Staging::Index, "fix: typo"), None, "nothing staged yet");
    let found = finding(root, Staging::Tracked, "fix: typo").expect("git commit -a");
    assert!(found.contains("removes 25 files") && !found.contains("on disk"), "{found}");
}

#[test]
fn moved_files_are_not_removals() {
    let dir = repo(25);
    let root = dir.path();
    fs::rename(root.join("gen"), root.join("fixtures")).expect("mv");
    assert_eq!(finding(root, Staging::All, "refactor: rename the folder"), None);
    git(root, &["add", "-A"]);
    assert_eq!(finding(root, Staging::Index, "refactor: rename the folder"), None);
}

#[test]
fn a_migration_to_another_extension_is_a_move() {
    let dir = repo(25);
    let root = dir.path();
    for i in 0..25 {
        fs::remove_file(root.join(format!("gen/data/file{i}.txt"))).expect("rm");
        fs::write(root.join(format!("gen/data/file{i}.json")), format!("{{\"id\":{i}}}"))
            .expect("write");
    }
    git(root, &["add", "-A"]);
    assert_eq!(finding(root, Staging::Index, "refactor: move the data to JSON"), None);
}

#[test]
fn a_merge_carries_the_deletions_of_the_other_branch() {
    let dir = repo(25);
    let root = dir.path();
    git(root, &["branch", "-M", "main"]);
    git(root, &["switch", "-qc", "cleanup"]);
    git(root, &["rm", "-r", "-q", "gen"]);
    git(root, &["commit", "-qm", "Removes: 25 files"]);
    git(root, &["switch", "-q", "main"]);
    fs::write(root.join("app.txt"), "app 3\n").expect("write");
    git(root, &["commit", "-qam", "fix: app"]);
    git(root, &["merge", "-q", "--no-commit", "--no-ff", "cleanup"]);
    assert_eq!(finding(root, Staging::Index, "Merge branch 'cleanup'"), None);
}

#[test]
fn the_check_can_be_tuned_and_turned_off() {
    let removal = Removal { files: vec!["a".into(), "b".into()], ..Removal::default() };
    let config = |enabled, mass_deletions| CommitIntentConfig { enabled, mass_deletions };
    assert!(unexplained(&removal, "fix", &config(true, 2)).is_some());
    assert_eq!(unexplained(&removal, "fix", &config(false, 2)), None);
    assert_eq!(unexplained(&Removal::default(), "fix", &config(true, 0)), None);
}

#[test]
fn the_number_must_stand_on_its_own() {
    for message in ["Removes: 655 files", "drop 655.", "(655)", "655-file cleanup"] {
        assert!(states_number(message, 655), "{message}");
    }
    for message in ["see #655", "v0.655", "1655 files", "6550", "655.2", "fix a655b", ""] {
        assert!(!states_number(message, 655), "{message}");
    }
}

#[test]
fn comments_and_the_verbose_diff_are_not_the_message() {
    let raw = "fix: typo\n# 30 files deleted\n# ------------------------ >8 ------------------------\n-30\n";
    assert_eq!(clean_message(raw), "fix: typo");
}
