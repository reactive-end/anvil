//! Non-destructive installer of Anvil's git hooks: `pre-commit` (`anvil check --staged --tier 0`)
//! and `commit-msg` (`anvil check --commit-msg`, the files a commit removes against its message).

use std::fs;
use std::path::{Path, PathBuf};

use anvil_core::commit_intent::COMMIT_MSG_HOOK_START;
use anvil_core::fs_util::atomic_write;
use anyhow::{Context, Result};

/// A git hook Anvil adds its snippet to, between `start` and `end`.
struct GitHook {
    name: &'static str,
    start: &'static str,
    end: &'static str,
    body: &'static str,
}

const PRE_COMMIT: GitHook = GitHook {
    name: "pre-commit",
    start: "# anvil:pre-commit:start",
    end: "# anvil:pre-commit:end",
    body: "if command -v anvil >/dev/null 2>&1; then\n  anvil check --staged --tier 0\nfi",
};
/// Only exit status 1 (a finding, or a check that could not run) stops the commit: an `anvil` older
/// than this hook answers the unknown option with 2, which must not lock the repository.
const COMMIT_MSG: GitHook = GitHook {
    name: "commit-msg",
    start: COMMIT_MSG_HOOK_START,
    end: "# anvil:commit-msg:end",
    body: "if command -v anvil >/dev/null 2>&1; then\n  anvil check --commit-msg \"$1\"\n  [ $? -ne 1 ] || exit 1\nfi",
};

/// Installs or refreshes Anvil's snippets in `.git/hooks/`. Returns the hook files that changed:
/// none without a `.git` directory or when they are current.
pub fn install_git_hooks(repo_root: &Path) -> Result<Vec<PathBuf>> {
    let hooks_dir = repo_root.join(".git").join("hooks");
    if !repo_root.join(".git").is_dir() {
        return Ok(Vec::new());
    }
    let mut changed = Vec::new();
    for hook in [&PRE_COMMIT, &COMMIT_MSG] {
        let path = hooks_dir.join(hook.name);
        let existing = fs::read_to_string(&path).unwrap_or_default();
        let updated = hook.merge_into(&existing);
        if existing == updated {
            continue;
        }
        atomic_write(&path, updated.as_bytes())
            .with_context(|| format!("failed to write {}", path.display()))?;
        set_executable_if_unix(&path)?;
        changed.push(path);
    }
    Ok(changed)
}

/// [`install_git_hooks`] for a repository that already took Anvil's `pre-commit` hook: a newer
/// Anvil brings the hooks it adds without anyone asking for git hooks again.
pub fn refresh_git_hooks(repo_root: &Path) -> Result<Vec<PathBuf>> {
    let pre_commit = repo_root.join(".git").join("hooks").join(PRE_COMMIT.name);
    if fs::read_to_string(pre_commit).is_ok_and(|hook| hook.contains(PRE_COMMIT.start)) {
        install_git_hooks(repo_root)
    } else {
        Ok(Vec::new())
    }
}

impl GitHook {
    fn snippet(&self) -> String {
        format!("{}\n{}\n{}", self.start, self.body, self.end)
    }

    /// `existing` with the snippet replaced in place, or appended after what the user wrote.
    fn merge_into(&self, existing: &str) -> String {
        let snippet = self.snippet();
        if existing.trim().is_empty() {
            return format!("#!/bin/sh\n{snippet}\n");
        }
        if let Some(start) = existing.find(self.start)
            && let Some(rel_end) = existing[start..].find(self.end)
        {
            let end = start + rel_end + self.end.len();
            let before = existing[..start].trim_end_matches(['\r', '\n']);
            let after = existing[end..].trim_start_matches(['\r', '\n']);
            return match (before.is_empty(), after.is_empty()) {
                (true, true) => format!("{snippet}\n"),
                (true, false) => format!("{snippet}\n\n{after}\n"),
                (false, true) => format!("{before}\n\n{snippet}\n"),
                (false, false) => format!("{before}\n\n{snippet}\n\n{after}\n"),
            };
        }
        let body = existing.trim_end_matches(['\r', '\n']);
        format!("{body}\n\n{snippet}\n")
    }
}

#[cfg(unix)]
fn set_executable_if_unix(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = fs::metadata(path)?.permissions();
    perms.set_mode(0o755);
    fs::set_permissions(path, perms)?;
    Ok(())
}

#[cfg(not(unix))]
fn set_executable_if_unix(_path: &Path) -> Result<()> {
    Ok(())
}
