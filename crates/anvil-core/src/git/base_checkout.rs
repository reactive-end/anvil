//! A throwaway checkout of an earlier commit, to run something on the code before a change.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

use super::repo_root;

/// Inside the repository, so that Node finds the packages of the folders above it.
const BASE_DIR: &str = ".harness/.state/base";

/// A detached worktree under `.harness/.state/base/`, removed when dropped.
#[derive(Debug)]
pub struct BaseCheckout {
    repo: PathBuf,
    dir: PathBuf,
}

impl BaseCheckout {
    pub fn create(repo: &Path, commit: &str) -> Result<Self> {
        if repo_root(repo)? != repo {
            bail!("only the whole repository can be checked out at another commit");
        }
        let short = commit.get(..12).unwrap_or(commit);
        let dir = repo.join(BASE_DIR).join(format!("{short}-{}", std::process::id()));
        let checkout = Self { repo: repo.to_path_buf(), dir };
        let out = Command::new("git")
            .args(["worktree", "add", "--detach", "--quiet"])
            .arg(&checkout.dir)
            .arg(commit)
            .current_dir(repo)
            .output()
            .context("failed to run git worktree")?;
        if !out.status.success() {
            bail!("git worktree add failed: {}", String::from_utf8_lossy(&out.stderr).trim());
        }
        Ok(checkout)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

impl Drop for BaseCheckout {
    fn drop(&mut self) {
        let _ = Command::new("git")
            .args(["worktree", "remove", "--force"])
            .arg(&self.dir)
            .current_dir(&self.repo)
            .output();
    }
}

/// For a folder inside a [`BaseCheckout`], the same folder of the repository it was made from,
/// where the installed tools are.
pub fn original_of(path: &Path) -> Option<PathBuf> {
    let text = path.to_string_lossy().replace('\\', "/");
    let (repo, inside) = text.split_once(&format!("/{BASE_DIR}/"))?;
    let rest = inside.split_once('/').map_or("", |(_, rest)| rest);
    Some(if rest.is_empty() { PathBuf::from(repo) } else { Path::new(repo).join(rest) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_of_the_checkout_maps_to_the_repository() {
        let base = Path::new("/home/ada/repo/.harness/.state/base/abc-1");
        assert_eq!(original_of(base), Some(PathBuf::from("/home/ada/repo")));
        assert_eq!(original_of(&base.join("api")), Some(PathBuf::from("/home/ada/repo/api")));
        assert_eq!(original_of(Path::new("/home/ada/repo/api")), None);
    }
}
