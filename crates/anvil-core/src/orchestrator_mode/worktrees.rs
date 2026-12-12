//! Scope entries outside the repository that are still the workspace's own code: files inside a
//! linked git worktree (`git worktree add ../wt/<branch>`) of the repository or of a subrepository.

use std::fs;
use std::path::{Component, Path, PathBuf};

/// The linked worktrees of `repos`, read from each `.git/worktrees/<name>/gitdir` (no `git` call,
/// so a hook stays fast). Worktrees whose folder is gone are left out.
pub fn linked_worktrees(repos: &[PathBuf]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for repo in repos {
        let Ok(entries) = fs::read_dir(repo.join(".git").join("worktrees")) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(gitdir) = fs::read_to_string(entry.path().join("gitdir")) else {
                continue;
            };
            let dot_git = PathBuf::from(gitdir.trim());
            if let Some(tree) = dot_git.parent().filter(|tree| tree.is_dir())
                && !found.iter().any(|known: &PathBuf| path_key(known) == path_key(tree))
            {
                found.push(tree.to_path_buf());
            }
        }
    }
    found
}

/// A path as scope entries and write targets are compared outside the repository: lexically
/// cleaned, forward slashes, no `\\?\` prefix, an upper-case drive letter, and a Git Bash
/// `/c/...` read as `C:/...` on Windows.
pub fn path_key(path: &Path) -> String {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    let text = out.to_string_lossy().replace('\\', "/");
    let text = text.strip_prefix("//?/").unwrap_or(&text);
    let text = git_bash_drive(text).unwrap_or_else(|| text.to_owned());
    upper_drive(&text).trim_end_matches('/').to_owned()
}

/// The entry `raw` (absolute, or relative to `root` with `..`) as a [`path_key`], when it lies
/// strictly inside one of `worktrees`: naming a whole worktree is as unbounded as `.`.
pub fn worktree_entry(raw: &str, root: &Path, worktrees: &[PathBuf]) -> Option<String> {
    let windows_drive = git_bash_drive(raw).map(PathBuf::from);
    let path = windows_drive.unwrap_or_else(|| root.join(raw));
    let key = path_key(&path);
    worktrees.iter().map(|tree| path_key(tree)).find_map(|tree| {
        let inside = key.len() > tree.len() + 1 && starts_with_dir(&key, &tree);
        inside.then(|| key.clone())
    })
}

/// Whether `key` is `dir` or inside it; on Windows the comparison ignores case.
pub fn starts_with_dir(key: &str, dir: &str) -> bool {
    let (key, dir) = if cfg!(windows) {
        (key.to_ascii_lowercase(), dir.to_ascii_lowercase())
    } else {
        (key.to_owned(), dir.to_owned())
    };
    key == dir || key.starts_with(&format!("{dir}/"))
}

/// Whether `entry` is an absolute path key rather than a repository-relative path.
pub fn is_absolute_key(entry: &str) -> bool {
    entry.starts_with('/') || entry.as_bytes().get(1) == Some(&b':')
}

fn git_bash_drive(text: &str) -> Option<String> {
    if !cfg!(windows) {
        return None;
    }
    let mut parts = text.strip_prefix('/')?.splitn(2, '/');
    let drive =
        parts.next().filter(|d| d.len() == 1 && d.chars().all(|c| c.is_ascii_alphabetic()))?;
    Some(format!("{}:/{}", drive.to_ascii_uppercase(), parts.next().unwrap_or_default()))
}

fn upper_drive(text: &str) -> String {
    match text.as_bytes() {
        [drive, b':', ..] if drive.is_ascii_alphabetic() => {
            format!("{}{}", char::from(*drive).to_ascii_uppercase(), &text[1..])
        }
        _ => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    /// A repository with one linked worktree at `<tmp>/wt/feat`, laid out as git writes it.
    fn repo_with_worktree() -> (TempDir, PathBuf, PathBuf) {
        let tmp = TempDir::new().unwrap();
        let repo = tmp.path().join("repo");
        let tree = tmp.path().join("wt").join("feat");
        let meta = repo.join(".git").join("worktrees").join("feat");
        fs::create_dir_all(&meta).unwrap();
        fs::create_dir_all(tree.join("src")).unwrap();
        fs::write(meta.join("gitdir"), format!("{}\n", tree.join(".git").display())).unwrap();
        (tmp, repo, tree)
    }

    #[test]
    fn worktrees_come_from_the_git_metadata() {
        let (_tmp, repo, tree) = repo_with_worktree();
        let found = linked_worktrees(std::slice::from_ref(&repo));
        assert_eq!(found.len(), 1);
        assert_eq!(path_key(&found[0]), path_key(&tree));
        assert!(linked_worktrees(&[repo.join("missing")]).is_empty());
    }

    #[test]
    fn only_paths_strictly_inside_a_worktree_are_entries() {
        let (_tmp, repo, tree) = repo_with_worktree();
        let trees = linked_worktrees(std::slice::from_ref(&repo));
        let relative = worktree_entry("../wt/feat/src/app.py", &repo, &trees);
        assert_eq!(relative, Some(path_key(&tree.join("src").join("app.py"))));
        let absolute = tree.join("src").to_string_lossy().into_owned();
        assert_eq!(worktree_entry(&absolute, &repo, &trees), Some(path_key(&tree.join("src"))));
        assert_eq!(worktree_entry("../wt/feat", &repo, &trees), None, "a whole worktree");
        assert_eq!(worktree_entry("../elsewhere/a.py", &repo, &trees), None);
        assert_eq!(worktree_entry("../wt/feat/src/a.py", &repo, &[]), None);
    }

    #[test]
    fn a_brief_may_scope_files_of_a_linked_worktree() {
        use crate::orchestrator_mode::{parse_scope, parse_scope_in, scope_allows};
        let (_tmp, repo, tree) = repo_with_worktree();
        let trees = linked_worktrees(std::slice::from_ref(&repo));
        let scope = parse_scope_in("SCOPE: src/a.rs, ../wt/feat/src", &repo, &trees).unwrap();
        assert_eq!(scope[0], "src/a.rs");
        assert!(scope_allows(&scope, "src/a.rs"));
        assert!(scope_allows(&scope, &path_key(&tree.join("src").join("app.py"))));
        assert!(!scope_allows(&scope, &path_key(&tree.join("README.md"))));
        assert!(parse_scope("SCOPE: ../wt/feat/src").is_err(), "no worktrees given");
        let err = parse_scope_in("SCOPE: ../other/x.py", &repo, &trees).unwrap_err();
        assert!(err.to_string().contains("git worktrees"), "{err}");
    }

    #[test]
    fn keys_are_comparable_across_spellings() {
        assert_eq!(path_key(Path::new("a/./b/../c/")), "a/c");
        assert!(is_absolute_key("C:/x") && is_absolute_key("/x") && !is_absolute_key("src/x"));
        assert!(starts_with_dir("a/b/c", "a/b") && !starts_with_dir("a/bc", "a/b"));
        if cfg!(windows) {
            assert_eq!(path_key(Path::new(r"c:\Dev\wt\a.py")), "C:/Dev/wt/a.py");
            assert_eq!(path_key(Path::new("/c/Dev/wt")), "C:/Dev/wt");
            assert!(starts_with_dir("C:/dev/WT/a.py", "c:/Dev/wt"));
        }
    }
}
