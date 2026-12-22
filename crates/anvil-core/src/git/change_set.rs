//! What a check compares: the uncommitted change, the index, or everything since a branch left
//! its base.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use rustc_hash::FxHashMap;

use super::{
    DiffScope, LineChanges, batched_diffs_since, batched_staged_diffs, batched_working_tree_diffs,
    changed_files, line_changes_of, new_file_diff, run_git_unquoted, sort_dedup,
    working_tree_status,
};

/// The change under judgement.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum ChangeSet {
    /// Tracked edits against `HEAD`, plus untracked files.
    #[default]
    Uncommitted,
    /// What the index records (`--staged`, the pre-commit hook).
    Staged,
    /// Everything since this commit, uncommitted edits included.
    Since(String),
}

/// The files of a change, relative to the repository root.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangedPaths {
    pub all: Vec<String>,
    /// The ones the change creates.
    pub added: Vec<String>,
}

impl ChangeSet {
    /// The commit that holds the code before the change.
    pub fn starts_from(&self) -> &str {
        match self {
            Self::Since(commit) => commit,
            Self::Uncommitted | Self::Staged => "HEAD",
        }
    }

    /// The change of the current branch since it left `reference` (`origin/main`, a tag, a hash).
    pub fn since(repo_root: &Path, reference: &str) -> Result<Self> {
        let commit = format!("{reference}^{{commit}}");
        let verify = ["rev-parse", "--verify", "--quiet", "--end-of-options", &commit];
        let base = run_git_unquoted(repo_root, &verify).map_err(|_| {
            anyhow::anyhow!(
                "`{reference}` is not a commit of this clone; fetch it first (`git fetch origin`, \
                 or `fetch-depth: 0` in actions/checkout)"
            )
        })?;
        let fork = run_git_unquoted(repo_root, &["merge-base", base.trim(), "HEAD"]).with_context(
            || {
                format!(
                    "`{reference}` and HEAD share no history here; a shallow clone hides it \
                     (`git fetch --unshallow`, or `fetch-depth: 0` in actions/checkout)"
                )
            },
        )?;
        match fork.trim() {
            "" => bail!("`{reference}` and HEAD share no history"),
            commit => Ok(Self::Since(commit.to_owned())),
        }
    }

    /// The changed files, untracked ones included unless only the index is judged.
    pub fn paths(&self, repo_root: &Path) -> Result<ChangedPaths> {
        let mut paths = ChangedPaths::default();
        let status = working_tree_status(repo_root)?;
        match self {
            Self::Uncommitted => {
                paths.added.extend(status.added);
                paths.all.extend(status.modified);
                paths.all.extend(status.deleted);
            }
            Self::Staged => {
                paths.all = changed_files(repo_root, DiffScope::Staged)?;
                paths.added = status.added;
                paths.added.retain(|path| paths.all.contains(path));
            }
            Self::Since(commit) => {
                let out = run_git_unquoted(
                    repo_root,
                    &["diff", "--name-status", "-z", "-M", commit, "--"],
                )?;
                collect_name_status(&out, &mut paths);
            }
        }
        if *self != Self::Staged {
            paths.added.extend(status.untracked);
        }
        paths.all.extend(paths.added.iter().cloned());
        sort_dedup(&mut paths.all);
        sort_dedup(&mut paths.added);
        Ok(paths)
    }

    /// Per-file diffs of the files git tracks.
    pub fn tracked_diffs(&self, repo_root: &Path) -> Result<FxHashMap<String, String>> {
        match self {
            Self::Uncommitted => batched_working_tree_diffs(repo_root),
            Self::Staged => batched_staged_diffs(repo_root),
            Self::Since(commit) => batched_diffs_since(repo_root, commit),
        }
    }

    /// Per-file diffs with each untracked file as a new file that adds all its lines, so rules
    /// over diffs also see files git does not track yet.
    pub fn diffs(&self, repo_root: &Path) -> Result<FxHashMap<String, String>> {
        let mut diffs = self.tracked_diffs(repo_root)?;
        for rel in self.untracked(repo_root)? {
            if let Some(diff) = new_file_diff(repo_root, &rel) {
                diffs.entry(rel).or_insert(diff);
            }
        }
        Ok(diffs)
    }

    /// Added line ranges and removal points, untracked files included.
    pub fn line_changes(&self, repo_root: &Path) -> Result<LineChanges> {
        let mut changes = line_changes_of(&self.tracked_diffs(repo_root)?);
        for path in self.untracked(repo_root)? {
            let lines = fs::read_to_string(repo_root.join(&path)).map(|text| text.lines().count());
            if let Ok(count @ 1..) = lines {
                changes.added.insert(path, vec![(1, u32::try_from(count).unwrap_or(u32::MAX))]);
            }
        }
        Ok(changes)
    }

    fn untracked(&self, repo_root: &Path) -> Result<Vec<String>> {
        if *self == Self::Staged {
            return Ok(Vec::new());
        }
        Ok(working_tree_status(repo_root)?.untracked)
    }
}

/// Reads `git diff --name-status -z`: a status, then one path, or two for a rename or a copy.
fn collect_name_status(out: &str, paths: &mut ChangedPaths) {
    let mut fields = out.split('\0').filter(|field| !field.is_empty());
    while let Some(status) = fields.next() {
        let moved = status.starts_with(['R', 'C']);
        if moved {
            fields.next();
        }
        let Some(path) = fields.next().map(|path| path.replace('\\', "/")) else {
            return;
        };
        if moved || status.starts_with('A') {
            paths.added.push(path);
        } else {
            paths.all.push(path);
        }
    }
}
