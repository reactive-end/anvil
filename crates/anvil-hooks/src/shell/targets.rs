//! Classifies recursive-deletion targets as routine cleanup or destructive.

use std::path::Path;

use super::dirs::{is_absolute, normalize};
use super::worktree::work_files;

const HOME_PREFIXES: &[&str] = &[
    "~",
    "$home",
    "${home}",
    "%userprofile%",
    "%homepath%",
    "$env:userprofile",
    "$env:home",
    "%systemroot%",
    "$env:systemroot",
    "%systemdrive%",
    "$env:systemdrive",
    "%programfiles%",
    "$env:programfiles",
];
/// Spellings of the current directory or the repository top level, read as `.`.
const WORKDIR_ALIASES: &[&str] = &[
    "$(pwd)",
    "$(pwd -p)",
    "`pwd`",
    "$pwd",
    "${pwd}",
    "%cd%",
    "$(get-location)",
    "$(git rev-parse --show-toplevel)",
];
const TEMP_PREFIXES: &[&str] =
    &["/tmp/", "/var/tmp/", "/private/tmp/", "/var/folders/", "/dev/shm/"];

/// How far an operation on a path goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Something inside the repository or a temporary folder.
    Routine,
    /// The whole repository, or its `.git`.
    WorkTree,
    /// The filesystem root, a home or system directory, or anything else outside the repository.
    Outside,
}

/// Where a command runs, seen from the repository it could damage.
#[derive(Debug, Clone, Copy)]
pub struct Site<'a> {
    root: &'a Path,
    /// The directory the command runs in: relative to `root` (empty for `root` itself) or absolute.
    dir: &'a str,
}

impl<'a> Site<'a> {
    pub const fn new(root: &'a Path, dir: &'a str) -> Self {
        Self { root, dir }
    }

    /// How far recursively deleting `raw` would go.
    pub fn reach(&self, raw: &str) -> Reach {
        let found = reach(self.root, &self.locate(raw));
        // `cd biuld; rm -rf *` stays in the repository when that folder does not exist.
        if found == Reach::Routine && self.may_not_enter() {
            return reach(self.root, raw);
        }
        found
    }

    /// Deleting `raw` recursively would take the root, a home, the working tree, `.git`, or
    /// something outside the repository.
    pub fn is_dangerous(&self, raw: &str) -> bool {
        self.reach(raw) != Reach::Routine
    }

    /// How many files under `raw` git tracks or has not saved yet; scratch paths hold none.
    pub fn work_files(&self, raw: &str) -> usize {
        let target = self.locate(raw);
        if self.is_foreign_scratch(&target) { 0 } else { work_files(self.root, &target) }
    }

    /// `path` lies in a temporary folder and not in the repository.
    pub fn is_foreign_scratch(&self, path: &str) -> bool {
        is_scratch_path(path) && !is_inside(self.root, path)
    }

    /// `raw` as the repository sees it: relative to its root, or absolute.
    fn locate(&self, raw: &str) -> String {
        let raw = strip_workdir_alias(raw);
        let rooted = raw.starts_with(['/', '\\', '~', '$', '%', '`'])
            || raw.as_bytes().get(1) == Some(&b':');
        if self.dir.is_empty() || rooted || raw.trim().is_empty() {
            return raw;
        }
        let joined = normalize(&format!("{}/{raw}", self.dir).replace('\\', "/"));
        if joined == ".." || joined.starts_with("../") {
            return normalize(&format!(
                "{}/{joined}",
                self.root.to_string_lossy().replace('\\', "/")
            ));
        }
        joined
    }

    fn may_not_enter(&self) -> bool {
        !self.dir.is_empty()
            && !is_absolute(self.dir)
            && self.root.is_dir()
            && !self.root.join(self.dir).is_dir()
    }
}

/// Classifies `raw`, relative to `root` or absolute, by what recursively deleting it would reach.
fn reach(root: &Path, raw: &str) -> Reach {
    let unified = workdir_relative(unify(raw));
    if unified.is_empty() {
        return Reach::Routine;
    }
    if HOME_PREFIXES.iter().any(|p| has_path_prefix(&unified, p)) {
        return Reach::Outside;
    }
    let (absolute, parts) = collapse(strip_contents_glob(&unified));
    let is_git_dir = parts.last().is_some_and(|p| p == ".git");
    let tree = |whole: bool| if whole { Reach::WorkTree } else { Reach::Routine };
    if !absolute {
        if parts.first().is_some_and(|p| p == "..") {
            return Reach::Outside;
        }
        let everything = matches!(parts.join("/").as_str(), "" | "*" | "**" | ".*");
        return tree(everything || is_git_dir);
    }
    let path = format!("/{}", parts.join("/"));
    let repo = repo_path(root);
    if path == repo && !parts.is_empty() {
        return Reach::WorkTree;
    }
    if is_below(&path, &repo) {
        return tree(is_git_dir);
    }
    if is_temp_path(&path) { Reach::Routine } else { Reach::Outside }
}

fn repo_path(root: &Path) -> String {
    format!("/{}", collapse(&unify(&root.to_string_lossy())).1.join("/"))
}

fn is_below(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder.trim_end_matches('/')).is_some_and(|rest| rest.starts_with('/'))
}

/// `true` when `target` is relative, or absolute inside `root`.
fn is_inside(root: &Path, target: &str) -> bool {
    let (absolute, parts) = collapse(&unify(target));
    let path = format!("/{}", parts.join("/"));
    let repo = repo_path(root);
    !absolute || path == repo || is_below(&path, &repo)
}

/// `raw` with a leading spelling of the current directory (`$PWD`, `$(pwd)`, `%CD%`) read as `.`.
pub fn strip_workdir_alias(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase().replace('\\', "/");
    let alias = WORKDIR_ALIASES
        .iter()
        .filter(|alias| !alias.contains("git "))
        .find(|alias| has_path_prefix(&lower, alias));
    alias.map_or_else(|| raw.to_owned(), |alias| format!(".{}", &raw[alias.len()..]))
}

/// Rewrites a leading working-directory alias (`$PWD`, `$(pwd)`, ...) to `.`.
fn workdir_relative(unified: String) -> String {
    match WORKDIR_ALIASES.iter().find(|alias| has_path_prefix(&unified, alias)) {
        Some(alias) => format!(".{}", &unified[alias.len()..]),
        None => unified,
    }
}

/// Returns `true` for absolute paths strictly inside a temporary directory.
pub fn is_scratch_path(raw: &str) -> bool {
    let (absolute, parts) = collapse(&unify(raw));
    absolute && is_temp_path(&format!("/{}", parts.join("/")))
}

/// Lowercases and rewrites Windows, MSYS, WSL, and Cygwin paths to a `/c:/dir` form.
fn unify(raw: &str) -> String {
    let mut text = raw.trim().replace('\\', "/").to_ascii_lowercase();
    if let Some(rest) = text.strip_prefix("//?/") {
        text = rest.to_owned();
    }
    let mounted = text
        .strip_prefix("/mnt/")
        .or_else(|| text.strip_prefix("/cygdrive/"))
        .or_else(|| text.strip_prefix('/').filter(|_| cfg!(windows)));
    if let Some(rest) = mounted
        && is_drive_segment(rest)
    {
        return format!("/{}:{}", &rest[..1], &rest[1..]);
    }
    let bytes = text.as_bytes();
    if bytes.get(1) == Some(&b':') && bytes[0].is_ascii_alphabetic() {
        return format!("/{text}");
    }
    text
}

fn is_drive_segment(rest: &str) -> bool {
    let bytes = rest.as_bytes();
    bytes.first().is_some_and(u8::is_ascii_alphabetic) && matches!(bytes.get(1), None | Some(b'/'))
}

fn has_path_prefix(text: &str, prefix: &str) -> bool {
    text.strip_prefix(prefix).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

fn strip_contents_glob(text: &str) -> &str {
    let mut cur = text;
    loop {
        let next = ["/**", "/*", "/.*", "/."]
            .iter()
            .find_map(|suffix| cur.strip_suffix(suffix))
            .unwrap_or(cur);
        if next == cur {
            return cur;
        }
        cur = if next.is_empty() { "/" } else { next };
    }
}

fn collapse(text: &str) -> (bool, Vec<String>) {
    let absolute = text.starts_with('/');
    let mut parts: Vec<String> = Vec::new();
    for seg in text.split('/') {
        match seg {
            "" | "." => {}
            ".." if parts.last().is_some_and(|p| p != "..") => {
                parts.pop();
            }
            ".." if absolute => {}
            other => parts.push(other.to_owned()),
        }
    }
    if absolute && parts.len() == 1 && parts[0].ends_with(':') {
        parts.clear();
    }
    (absolute, parts)
}

fn is_temp_path(path: &str) -> bool {
    let system_temp =
        format!("/{}/", collapse(&unify(&std::env::temp_dir().to_string_lossy())).1.join("/"));
    let under_system_temp =
        system_temp.len() > 2 && path.len() > system_temp.len() && path.starts_with(&system_temp);
    under_system_temp
        || path.contains("/appdata/local/temp/")
        || TEMP_PREFIXES.iter().any(|p| path.len() > p.len() && path.starts_with(p))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{Reach, Site};

    #[test]
    fn classifies_deletion_targets() {
        let site = Site::new(Path::new("/home/ada/repo"), "");
        for bad in [
            "/",
            "/*",
            "/.",
            "~",
            "~/x",
            "$HOME",
            "${HOME}/a",
            ".",
            "./",
            "./*",
            "*",
            "..",
            "../x",
            "a/../..",
            "/etc",
            "/home/ada",
            "/home/ada/repo",
            "/home/ada/repository",
            "C:\\",
            "C:\\Users",
            ".git",
            "sub/.git",
            "/tmp",
            "$env:USERPROFILE\\x",
            "a/..",
            "$PWD",
            "$(pwd)",
            "${PWD}/",
            "%CD%",
            "$(git rev-parse --show-toplevel)",
        ] {
            assert!(site.is_dangerous(bad), "{bad} should be dangerous");
        }
        for ok in [
            "src",
            "./target",
            "node_modules",
            "dist/*",
            "/home/ada/repo/target",
            "/tmp/build",
            "a/../b",
            "/home/ada/repo/sub/*",
            "",
            "$BUILD_DIR",
            "$(pwd)/build",
            "$PWD/dist/*",
            "$(mktemp -d)",
        ] {
            assert!(!site.is_dangerous(ok), "{ok} should be routine");
        }
    }

    #[test]
    fn a_target_is_judged_in_the_directory_the_command_runs_in() {
        let reach = |dir: &str, raw: &str| Site::new(Path::new("/home/ada/repo"), dir).reach(raw);
        assert_eq!(reach("sub", "*"), Reach::Routine);
        assert_eq!(reach("sub", "$PWD/*"), Reach::Routine);
        assert_eq!(reach("sub", ".."), Reach::WorkTree);
        assert_eq!(reach("sub", "../../other"), Reach::Outside);
        assert_eq!(reach("..", "repo"), Reach::WorkTree);
        assert_eq!(reach("..", "repo/target"), Reach::Routine);
        assert_eq!(reach("..", "other"), Reach::Outside);
        assert_eq!(reach("/home/ada", "Documents"), Reach::Outside);
        assert_eq!(reach("/home/ada", "*"), Reach::Outside);
        assert_eq!(reach("/home/ada/repo/sub", "x"), Reach::Routine);
        assert_eq!(reach("/tmp/scratch", "*"), Reach::Routine);
        assert_eq!(reach("/tmp/scratch", "../.."), Reach::Outside);
        assert_eq!(reach("/home/ada", "$TMPDIR/x"), Reach::Routine, "only the shell knows");
    }

    #[test]
    fn a_folder_that_does_not_exist_is_not_entered() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::create_dir(dir.path().join("build")).expect("build");
        assert_eq!(Site::new(dir.path(), "build").reach("*"), Reach::Routine);
        assert_eq!(Site::new(dir.path(), "biuld").reach("*"), Reach::WorkTree);
        assert_eq!(Site::new(dir.path(), "biuld").reach("dist"), Reach::Routine);
    }
}
