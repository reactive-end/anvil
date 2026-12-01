//! The directory each invocation of a command line runs in.

use std::path::{Path, PathBuf};

use super::expand::Invocation;

const CHANGE_DIR: &[&str] = &["cd", "chdir", "pushd", "set-location", "sl"];

/// Each invocation with the directory it runs in: a `cd` on the command line moves the ones after
/// it. Only top-level `cd`s count (a nested script keeps the directory it started in), and one
/// whose target cannot be read here (`cd`, `cd -`, `cd ~`) leaves the directory as it was.
pub fn with_dirs<'a>(
    start: &Path,
    invocations: &'a [Invocation],
) -> Vec<(PathBuf, &'a Invocation)> {
    let mut dir = start.to_path_buf();
    let mut out = Vec::new();
    for inv in invocations {
        if inv.depth == 0 && CHANGE_DIR.contains(&inv.name.as_str()) {
            let target = inv.args.iter().find(|a| !a.starts_with('-') || a.as_str() == "-");
            if let Some(target) = target.filter(|t| *t != "-" && !t.starts_with('~')) {
                dir = resolve(&dir, target);
            }
            continue;
        }
        out.push((dir.clone(), inv));
    }
    out
}

/// `target` resolved from `dir`; on Windows a Git Bash drive path (`/c/Users`) is `C:/Users`.
pub fn resolve(dir: &Path, target: &str) -> PathBuf {
    if cfg!(windows)
        && let [b'/', drive, rest @ ..] = target.as_bytes()
        && drive.is_ascii_alphabetic()
        && (rest.is_empty() || rest[0] == b'/')
    {
        let tail = target.get(3..).unwrap_or_default();
        return PathBuf::from(format!("{}:/{tail}", char::from(*drive).to_ascii_uppercase()));
    }
    dir.join(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::expand::expand;

    #[test]
    fn a_cd_moves_the_invocations_after_it() {
        let expansion = expand("cat a.txt && cd sub/dir && cat b.txt; cd .. && cat c.txt");
        let dirs: Vec<(PathBuf, String)> = with_dirs(Path::new("/repo"), &expansion.invocations)
            .into_iter()
            .map(|(dir, inv)| (dir, inv.args.join(" ")))
            .collect();
        assert_eq!(
            dirs,
            [
                (PathBuf::from("/repo"), "a.txt".to_owned()),
                (Path::new("/repo").join("sub/dir"), "b.txt".to_owned()),
                (Path::new("/repo").join("sub/dir").join(".."), "c.txt".to_owned()),
            ]
        );
    }

    #[test]
    fn unreadable_targets_keep_the_directory() {
        let expansion = expand("cd ~ && cat a.txt");
        let dirs = with_dirs(Path::new("/repo"), &expansion.invocations);
        assert_eq!(dirs[0].0, PathBuf::from("/repo"));
    }

    #[cfg(windows)]
    #[test]
    fn git_bash_drive_paths_become_windows_paths() {
        assert_eq!(resolve(Path::new("C:/x"), "/c/Users/me"), PathBuf::from("C:/Users/me"));
        assert_eq!(resolve(Path::new("C:/x"), "sub"), Path::new("C:/x").join("sub"));
    }
}
