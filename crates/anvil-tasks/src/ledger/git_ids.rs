//! What git knows about task ids beyond this checkout: other worktrees, committed branches, and
//! the shared lock that serializes allocation across worktrees.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::parse_short_seq_id;

/// Branches inspected for allocated ids, most recently committed first.
const MAX_REFS: usize = 32;

fn git(repo: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(repo)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The lock file in the git common directory, shared by every worktree of the repository.
pub(super) fn shared_lock_path(repo: &Path) -> Option<PathBuf> {
    let common = git(repo, &["rev-parse", "--git-common-dir"])?;
    let common = PathBuf::from(common.trim());
    let dir = if common.is_absolute() { common } else { repo.join(common) };
    dir.is_dir().then(|| dir.join("anvil-tasks-id.lock"))
}

/// The other worktrees of the repository (their uncommitted tasks count as allocated).
pub(super) fn other_worktrees(repo: &Path) -> Vec<PathBuf> {
    let Some(listing) = git(repo, &["worktree", "list", "--porcelain"]) else {
        return Vec::new();
    };
    let here = repo.canonicalize().ok();
    listing
        .lines()
        .filter_map(|line| line.strip_prefix("worktree "))
        .map(PathBuf::from)
        .filter(|path| path.canonicalize().ok() != here)
        .collect()
}

/// The highest `T-NNN` committed under `.harness/tasks/[group/]` on recent local and
/// remote-tracking branches.
pub(super) fn max_seq_on_branches(repo: &Path, group: Option<&str>) -> u32 {
    let count = format!("--count={MAX_REFS}");
    let Some(refs) = git(
        repo,
        &[
            "for-each-ref",
            "--sort=-committerdate",
            &count,
            "--format=%(refname)",
            "refs/heads",
            "refs/remotes",
        ],
    ) else {
        return 0;
    };
    let dir = match group {
        Some(g) => format!(".harness/tasks/{g}/"),
        None => ".harness/tasks/".to_owned(),
    };
    refs.lines()
        .filter(|r| !r.trim().is_empty() && !r.ends_with("/HEAD"))
        .filter_map(|r| git(repo, &["ls-tree", "--name-only", r.trim(), "--", &dir]))
        .flat_map(|names| {
            names
                .lines()
                .filter_map(|name| name.rsplit('/').next().and_then(parse_short_seq_id))
                .collect::<Vec<_>>()
        })
        .max()
        .unwrap_or(0)
}
