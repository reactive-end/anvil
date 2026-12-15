//! Compares what a commit does with what its message says.
//!
//! Tests and linters judge the code a commit adds; nothing notices the files it quietly drops. A
//! stray `git rm --cached`, or a tool that untracked files earlier, leaves deletions in the index
//! that the next unrelated commit (`test: ...`) carries along. A commit that removes many files, or
//! stops tracking files that are still on disk, therefore has to state how many in its message. A
//! number works in any language, and whoever writes it has seen it.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::config::commit_intent::CommitIntentConfig;
use crate::git::{repo_root, run_git_unquoted};

/// Marks Anvil's snippet in the `commit-msg` git hook, which checks the final index and message.
pub const COMMIT_MSG_HOOK_START: &str = "# anvil:commit-msg:start";
/// Files dropped from the index but still on disk from which the message must state the count,
/// unless the commit also changes a `.gitignore` (untracking what it ignores is one step).
const UNTRACKED_ON_DISK: usize = 5;
/// Folders named in the finding.
const SHOWN_FOLDERS: usize = 4;
/// Files in the git directory that mark an operation replaying changes already committed elsewhere:
/// the deletions are part of those commits, not of this message.
const REPLAYS: &[&str] = &[
    "MERGE_HEAD",
    "SQUASH_MSG",
    "REVERT_HEAD",
    "CHERRY_PICK_HEAD",
    "rebase-merge",
    "rebase-apply",
];
/// Everything after this line of a message file is the diff `git commit --verbose` shows.
const SCISSORS: &str = "------------------------ >8 ------------------------";

/// What the commit takes from the working tree on top of the index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Staging {
    /// Nothing: the index is final.
    #[default]
    Index,
    /// Changes and deletions of tracked files (`git commit -a`, `git add -u`).
    Tracked,
    /// Everything, new files included (`git add -A`).
    All,
}

/// The files a commit removes from the repository, moved files left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Removal {
    pub files: Vec<String>,
    /// How many of them are still on disk: they stop being tracked, nothing is deleted.
    pub on_disk: usize,
    /// The commit also changes a `.gitignore`.
    pub changes_ignore_rules: bool,
}

/// Lists what a commit made now would remove, or nothing while git replays other commits (merge,
/// revert, cherry-pick, rebase).
pub fn pending_removal(dir: &Path, staging: Staging) -> Result<Removal> {
    let top = repo_root(dir)?;
    if is_replaying(&top)? {
        return Ok(Removal::default());
    }
    let diff = run_git_unquoted(&top, &["diff", "--cached", "--name-status", "-M", "-z"])?;
    let mut change = parse_name_status(&diff);
    if staging != Staging::Index {
        let diff = run_git_unquoted(&top, &["diff", "--name-status", "-z"])?;
        let unstaged = parse_name_status(&diff);
        change.deleted.extend(unstaged.deleted);
        change.others.extend(unstaged.others);
    }
    if staging == Staging::All {
        let untracked =
            run_git_unquoted(&top, &["ls-files", "--others", "--exclude-standard", "-z"])?;
        change.added.extend(split_nul(&untracked).map(str::to_owned));
    }
    Ok(removal(&top, &change))
}

/// Why `message` does not account for `removal`, with how to fix either one; `None` when it does.
pub fn unexplained(
    removal: &Removal,
    message: &str,
    config: &CommitIntentConfig,
) -> Option<String> {
    let total = removal.files.len();
    let untracks = removal.on_disk >= UNTRACKED_ON_DISK && !removal.changes_ignore_rules;
    let is_large = total > 0 && total >= config.mass_deletions;
    if !config.enabled || !(untracks || is_large) || states_number(message, total) {
        return None;
    }
    let kept = match removal.on_disk {
        0 => String::new(),
        n if n == total => {
            " They are all still on disk: they would stop being tracked, which is easy to miss."
                .to_owned()
        }
        n => format!(" {n} of them are still on disk: they would only stop being tracked."),
    };
    let folders = folders(&removal.files);
    Some(format!(
        "Commit intent: this commit removes {total} files from the repository and its message does not say so.{kept} Most are in {}. If that is not what you meant, unstage them (`git restore --staged -- <folder>`) and commit only your change. If it is, state the number in the message, for example `Removes: {total} files`.",
        folders.join(", ")
    ))
}

/// The message as the commit will record it: comments and the `--verbose` diff dropped.
pub fn clean_message(raw: &str) -> String {
    raw.lines()
        .take_while(|line| !line.ends_with(SCISSORS))
        .filter(|line| !line.starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `true` when git runs Anvil's `commit-msg` hook in the repository holding `dir`.
pub fn hook_installed(dir: &Path) -> bool {
    run_git_unquoted(dir, &["rev-parse", "--git-path", "hooks/commit-msg"])
        .ok()
        .and_then(|path| std::fs::read_to_string(dir.join(path.trim())).ok())
        .is_some_and(|hook| hook.contains(COMMIT_MSG_HOOK_START))
}

#[derive(Debug, Default)]
struct IndexChange {
    added: Vec<String>,
    deleted: Vec<String>,
    /// Modified and renamed files (new name).
    others: Vec<String>,
}

fn is_replaying(top: &Path) -> Result<bool> {
    let out = Command::new("git")
        .args(["rev-parse", "--absolute-git-dir"])
        .current_dir(top)
        .output()
        .context("failed to run git rev-parse")?;
    if !out.status.success() {
        bail!("git rev-parse failed: {}", String::from_utf8_lossy(&out.stderr).trim());
    }
    let git_dir = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    Ok(REPLAYS.iter().any(|name| git_dir.join(name).exists()))
}

fn split_nul(text: &str) -> impl Iterator<Item = &str> {
    text.split('\0').filter(|part| !part.is_empty())
}

/// Parses `git diff --name-status -z`: `<status>\0<path>\0`, with two paths for a rename.
fn parse_name_status(text: &str) -> IndexChange {
    let mut change = IndexChange::default();
    let mut fields = split_nul(text);
    while let (Some(status), Some(path)) = (fields.next(), fields.next()) {
        match status.as_bytes()[0] {
            b'A' => change.added.push(path.to_owned()),
            b'D' => change.deleted.push(path.to_owned()),
            b'R' | b'C' => change.others.extend(fields.next().map(str::to_owned)),
            _ => change.others.push(path.to_owned()),
        }
    }
    change
}

fn removal(top: &Path, change: &IndexChange) -> Removal {
    let added: HashSet<&str> = change.added.iter().map(String::as_str).collect();
    let mut moved: HashMap<String, usize> = HashMap::new();
    for path in &change.added {
        *moved.entry(stem(path)).or_default() += 1;
    }
    let mut files: Vec<String> = change
        .deleted
        .iter()
        .filter(|path| !added.contains(path.as_str()))
        .filter(|path| match moved.get_mut(&stem(path)) {
            Some(left) if *left > 0 => {
                *left -= 1;
                false
            }
            _ => true,
        })
        .cloned()
        .collect();
    files.sort();
    files.dedup();
    let on_disk = files.iter().filter(|path| top.join(path).is_file()).count();
    let changes_ignore_rules = change
        .added
        .iter()
        .chain(&change.others)
        .any(|path| path.rsplit('/').next() == Some(".gitignore"));
    Removal { files, on_disk, changes_ignore_rules }
}

/// The file name without folder, extension, or case: a file added under the same one is the deleted
/// file moved (`src/user.js` -> `lib/user.ts`), even when git sees too little in common.
fn stem(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    if stem.is_empty() { name } else { stem }.to_lowercase()
}

/// The folders holding most of `files`, as `` `folder/` (count) ``.
fn folders(files: &[String]) -> Vec<String> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for path in files {
        let parts: Vec<&str> = path.split('/').collect();
        let depth = parts.len().saturating_sub(1).min(2);
        let folder =
            if depth == 0 { path.clone() } else { format!("{}/", parts[..depth].join("/")) };
        *counts.entry(folder).or_default() += 1;
    }
    let mut counts: Vec<(String, usize)> = counts.into_iter().collect();
    counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    counts.iter().take(SHOWN_FOLDERS).map(|(folder, n)| format!("`{folder}` ({n})")).collect()
}

/// `true` when `message` holds `number` on its own: `655 files`, not `#655`, `v1.655`, or `1655`.
fn states_number(message: &str, number: usize) -> bool {
    let digits = number.to_string();
    message.match_indices(&digits).any(|(at, _)| {
        let before = message[..at].chars().next_back();
        let mut after = message[at + digits.len()..].chars();
        let (next, second) = (after.next(), after.next());
        let glued = |c: char| c.is_alphanumeric() || c == '_';
        !before.is_some_and(|c| glued(c) || matches!(c, '#' | '.' | '/' | '-'))
            && !next.is_some_and(glued)
            && !(next == Some('.') && second.is_some_and(|c| c.is_ascii_digit()))
    })
}

#[cfg(test)]
mod tests;
