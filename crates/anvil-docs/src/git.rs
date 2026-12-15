//! The few git queries documentation freshness needs.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::process::Command;

use anvil_core::git::working_tree_status;
use chrono::{DateTime, SecondsFormat, Utc};

fn run(root: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git").arg("-C").arg(root).args(args).output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Abbreviated `HEAD` commit, or `None` outside a repository or before the first commit.
pub fn head_short(root: &Path) -> Option<String> {
    let out = run(root, &["rev-parse", "--short=12", "HEAD"])?;
    Some(out.trim().to_owned()).filter(|sha| !sha.is_empty())
}

/// `true` when `commit` names a commit of the repository.
pub fn commit_exists(root: &Path, commit: &str) -> bool {
    if commit.is_empty() || commit.starts_with('-') {
        return false;
    }
    run(root, &["cat-file", "-e", &format!("{commit}^{{commit}}")]).is_some()
}

/// Repo-relative files that differ from `commit`: committed changes since it, plus uncommitted and
/// untracked changes in the working tree. `None` when `commit` is unknown.
pub fn changed_since(root: &Path, commit: &str) -> Option<BTreeSet<String>> {
    if !commit_exists(root, commit) {
        return None;
    }
    let listed = run(root, &["-c", "core.quotepath=off", "diff", "--name-only", "-z", commit])?;
    let mut files: BTreeSet<String> =
        listed.split('\0').filter(|p| !p.is_empty()).map(|p| p.replace('\\', "/")).collect();
    if let Ok(status) = working_tree_status(root) {
        files.extend(
            status
                .added
                .into_iter()
                .chain(status.modified)
                .chain(status.deleted)
                .chain(status.untracked),
        );
    }
    files.retain(|f| !f.starts_with(".harness/docs/") && !f.starts_with(".harness/.state/"));
    Some(files)
}

/// Committer date (RFC 3339) of the last commit that touched `path`, or `None` when none did.
pub fn last_commit_date(root: &Path, path: &str) -> Option<String> {
    let out = run(root, &["log", "-1", "--format=%cI", "--", path])?;
    Some(out.trim().to_owned()).filter(|date| !date.is_empty())
}

/// The last commit of this line of history made at or before `at`: the code as it was when work
/// that began then started. Only first parents count, so a merged branch is part of the change.
pub fn commit_at(root: &Path, at: DateTime<Utc>) -> Option<String> {
    let before = format!("--before={}", iso(at));
    let out = run(root, &["rev-list", "-1", "--first-parent", &before, "HEAD"])?;
    Some(out.trim().to_owned()).filter(|sha| !sha.is_empty())
}

/// Files of the commits this git user made since `since`. Merges and other people's commits (a
/// pull) are not this user's work.
pub fn committed_since(root: &Path, since: DateTime<Utc>) -> Vec<String> {
    let Some(me) = run(root, &["config", "user.email"]) else {
        return Vec::new();
    };
    let after = format!("--since={}", iso(since));
    let args = ["-c", "core.quotepath=off", "log", "--no-merges", &after, "--format=%x01%ce"];
    let log = run(root, &[&args[..], &["--name-only", "HEAD"]].concat()).unwrap_or_default();
    let mut files = BTreeSet::new();
    for commit in log.split('\u{1}').skip(1) {
        let mut lines = commit.lines();
        if lines.next().is_some_and(|email| email.eq_ignore_ascii_case(me.trim())) {
            files.extend(lines.filter(|line| !line.is_empty()).map(str::to_owned));
        }
    }
    files.into_iter().collect()
}

/// Added plus removed lines of every tracked file that differs from `commit`, working tree
/// included. A binary file counts none. `None` when git cannot compare.
pub fn line_counts(root: &Path, commit: &str) -> Option<HashMap<String, usize>> {
    let out = run(root, &["diff", "--numstat", "--no-renames", "-z", commit, "--"])?;
    let counts = out.split('\0').filter_map(|row| {
        let mut cols = row.splitn(3, '\t');
        let added: usize = cols.next()?.trim().parse().unwrap_or(0);
        let removed: usize = cols.next()?.parse().unwrap_or(0);
        Some((cols.next()?.to_owned(), added + removed))
    });
    Some(counts.collect())
}

/// Tracked files that `commit` did not have.
pub fn added_since(root: &Path, commit: &str) -> BTreeSet<String> {
    let args = ["diff", "--name-only", "--diff-filter=A", "--no-renames", "-z", commit, "--"];
    let out = run(root, &args).unwrap_or_default();
    out.split('\0').filter(|path| !path.is_empty()).map(str::to_owned).collect()
}

/// Git compares dates by the second.
fn iso(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Secs, true)
}
