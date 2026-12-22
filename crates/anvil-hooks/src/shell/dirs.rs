//! The directory each invocation of a command line runs in, followed through `cd`, `pushd`,
//! subshells, and nested scripts, so every guard judges a relative path where it really lands.

use std::path::{Component, Path, PathBuf};

use anvil_core::user_config::home_dir;

use super::cmdlets::powershell_writes;
use super::expand::Invocation;
use super::targets::strip_workdir_alias;

/// Spellings of the home directory that a shell expands.
const HOME_ALIASES: &[&str] =
    &["~", "$HOME", "${HOME}", "%USERPROFILE%", "$env:USERPROFILE", "$env:HOME"];

/// Each invocation with the directory it runs in, relative to the session's (empty: the session's
/// own) or absolute; `None` after a `cd` whose target only the shell knows.
pub fn with_directories(invocations: &[Invocation]) -> Vec<(&Invocation, Option<String>)> {
    let mut dirs = WorkingDirs::default();
    let mut out = Vec::with_capacity(invocations.len());
    for inv in invocations {
        let frame = dirs.enter(&inv.scope);
        out.push((inv, frame.dir.clone()));
        frame.follow(inv);
    }
    out
}

/// [`with_directories`] as filesystem paths below `start`, without the `cd`s themselves; an unknown
/// directory reads as `start`.
pub fn with_dirs<'a>(
    start: &Path,
    invocations: &'a [Invocation],
) -> Vec<(PathBuf, &'a Invocation)> {
    with_directories(invocations)
        .into_iter()
        .filter(|(inv, _)| change_of(inv).is_none())
        .map(|(inv, base)| match base.as_deref() {
            None | Some("") => (start.to_path_buf(), inv),
            Some(dir) => (clean(&resolve(start, dir)), inv),
        })
        .collect()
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

/// Joins `raw` onto `base` and normalises it, with `~` and `$PWD` spelled out; `None` when it
/// cannot be known statically.
pub fn join(base: Option<&str>, raw: &str) -> Option<String> {
    let expanded = expand_home(raw).unwrap_or_else(|| strip_workdir_alias(raw));
    if has_unexpanded_variable(&expanded) {
        return None;
    }
    let unified = expanded.replace('\\', "/");
    if is_absolute(&unified) {
        return Some(normalize(&unified));
    }
    let base = base?;
    Some(normalize(&if base.is_empty() { unified } else { format!("{base}/{unified}") }))
}

/// Removes `.` and `..` segments without touching the filesystem.
pub fn clean(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(out.components().next_back(), Some(Component::Normal(_))) {
                    out.pop();
                } else if !matches!(out.components().next_back(), Some(Component::RootDir)) {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// `true` for `/x`, `C:/x`, and an unresolved `~/x`.
pub fn is_absolute(unified: &str) -> bool {
    let bytes = unified.as_bytes();
    unified.starts_with('/')
        || unified == "~"
        || unified.starts_with("~/")
        || (bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic())
}

/// `raw` with a leading home-directory spelling replaced by the directory itself (`~` when the
/// environment does not name one); `None` when it does not start with one.
fn expand_home(raw: &str) -> Option<String> {
    let rest = HOME_ALIASES.iter().find_map(|alias| {
        let head = raw.get(..alias.len())?;
        let rest = &raw[alias.len()..];
        (head.eq_ignore_ascii_case(alias) && (rest.is_empty() || rest.starts_with(['/', '\\'])))
            .then_some(rest)
    })?;
    let home = home_dir().map_or_else(|| "~".to_owned(), |dir| dir.to_string_lossy().into_owned());
    Some(format!("{}{rest}", home.trim_end_matches(['/', '\\'])))
}

/// What a command does to the directory of its shell.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Change {
    /// `cd <target>`; `None` when the target is not a literal.
    To(Option<String>),
    /// `pushd <target>`.
    Push(Option<String>),
    /// `cd -`.
    Back,
    /// `popd`.
    Pop,
}

fn change_of(inv: &Invocation) -> Option<Change> {
    let operand = || inv.args.iter().find(|a| !is_cd_option(a)).cloned();
    let home = || Some("~".to_owned());
    Some(match inv.name.as_str() {
        "cd" | "chdir" => match operand() {
            Some(target) if target == "-" => Change::Back,
            target => Change::To(target.or_else(home)),
        },
        "set-location" | "sl" => match powershell_writes(&inv.name, &inv.args).into_iter().next() {
            Some(target) if target == "-" => Change::Back,
            target => Change::To(target),
        },
        "pushd" | "push-location" => Change::Push(operand()),
        "popd" | "pop-location" => Change::Pop,
        _ => return None,
    })
}

fn is_cd_option(arg: &str) -> bool {
    matches!(arg, "-L" | "-P" | "-e" | "-@" | "--" | "-Path" | "-LiteralPath")
        || arg.eq_ignore_ascii_case("/d")
}

/// The directory of one shell, and where `cd -` and `popd` lead.
#[derive(Debug, Clone, Default)]
struct Frame {
    scope: usize,
    dir: Option<String>,
    previous: Option<String>,
    pushed: Vec<Option<String>>,
}

impl Frame {
    fn follow(&mut self, inv: &Invocation) {
        let Some(change) = change_of(inv) else {
            return;
        };
        let resolved = |target: Option<String>| target.and_then(|t| join(self.dir.as_deref(), &t));
        let next = match change {
            Change::To(target) => resolved(target),
            Change::Push(target) => {
                let next = resolved(target);
                self.pushed.push(self.dir.clone());
                next
            }
            Change::Back => self.previous.clone(),
            Change::Pop => self.pushed.pop().flatten(),
        };
        self.previous = std::mem::replace(&mut self.dir, next);
    }
}

/// The shells the command line has open, outermost first. A nested one starts in its parent's
/// directory, and what it changes does not outlive it.
struct WorkingDirs(Vec<Frame>);

impl Default for WorkingDirs {
    fn default() -> Self {
        Self(vec![Frame { dir: Some(String::new()), ..Frame::default() }])
    }
}

impl WorkingDirs {
    fn enter(&mut self, scope: &[usize]) -> &mut Frame {
        let shared =
            self.0[1..].iter().zip(scope).take_while(|(frame, id)| frame.scope == **id).count();
        self.0.truncate(shared + 1);
        for id in &scope[shared..] {
            let parent = self.0[self.0.len() - 1].clone();
            self.0.push(Frame { scope: *id, ..parent });
        }
        let last = self.0.len() - 1;
        &mut self.0[last]
    }
}

/// Removes empty, `.` and `..` segments of a path written with `/`.
pub fn normalize(unified: &str) -> String {
    let rooted = unified.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in unified.split('/').filter(|p| !p.is_empty() && *p != ".") {
        if part != ".." {
            parts.push(part);
            continue;
        }
        match parts.last() {
            Some(last) if last.ends_with(':') => {}
            Some(last) if *last != ".." => {
                parts.pop();
            }
            _ if rooted => {}
            _ => parts.push(part),
        }
    }
    let joined = parts.join("/");
    match (rooted, joined.is_empty()) {
        (true, _) => format!("/{joined}"),
        (false, true) => ".".to_owned(),
        (false, false) => joined,
    }
}

/// `$X`, `${X}`, `$(...)`, `$env:X`, and `%X%` are only known to the shell that runs the command.
fn has_unexpanded_variable(operand: &str) -> bool {
    let chars: Vec<char> = operand.chars().collect();
    chars.iter().enumerate().any(|(i, ch)| match ch {
        '$' => chars
            .get(i + 1)
            .is_some_and(|next| next.is_ascii_alphanumeric() || matches!(next, '_' | '{' | '(')),
        '%' => chars[i + 1..]
            .iter()
            .position(|c| *c == '%')
            .is_some_and(|end| end > 0 && chars[i + 1..i + 1 + end].iter().all(is_variable_char)),
        _ => false,
    })
}

fn is_variable_char(ch: &char) -> bool {
    ch.is_ascii_alphanumeric() || *ch == '_'
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::expand::expand;

    /// The directory the `probe` commands of `cmd` run in.
    fn probed(cmd: &str) -> Vec<Option<String>> {
        with_directories(&expand(cmd).invocations)
            .into_iter()
            .filter(|(inv, _)| inv.name == "probe")
            .map(|(_, dir)| dir)
            .collect()
    }

    fn at(dir: &str) -> Vec<Option<String>> {
        vec![Some(dir.to_owned())]
    }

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
                (Path::new("/repo").join("sub").join("dir"), "b.txt".to_owned()),
                (Path::new("/repo").join("sub"), "c.txt".to_owned()),
            ]
        );
    }

    #[test]
    fn home_spellings_lead_to_the_home_directory() {
        let home = home_dir().expect("home").to_string_lossy().replace('\\', "/");
        for cmd in ["cd; probe", "cd ~ && probe", "cd $HOME && probe", "cd \"${HOME}\"; probe"] {
            assert_eq!(probed(cmd), at(&home), "{cmd}");
        }
        assert_eq!(probed("cd ~/docs && probe"), at(&format!("{home}/docs")));
        assert_eq!(probed("Set-Location $env:USERPROFILE; probe"), at(&home));
    }

    #[test]
    fn a_directory_change_ends_with_its_shell() {
        assert_eq!(probed("(cd sub && ls); probe"), at(""));
        assert_eq!(probed("(cd sub && probe)"), at("sub"));
        assert_eq!(probed("(cd a); (cd b; probe)"), at("b"));
        assert_eq!(probed("cd a && (cd b && ls) && probe"), at("a"));
        assert_eq!(probed("bash -c 'cd /tmp; ls'; probe"), at(""));
        assert_eq!(probed("eval 'cd sub' && probe"), at("sub"), "eval runs in the same shell");
        assert_eq!(probed("cd sub && echo $(probe)"), at("sub"));
        assert_eq!(probed("echo $(probe) && cd sub"), at(""));
        assert_eq!(probed("case $x in a) cd sub;; esac; probe"), at("sub"));
    }

    #[test]
    fn going_back_returns_to_the_directory_before() {
        assert_eq!(probed("pushd a; popd; probe"), at(""));
        assert_eq!(probed("cd a && cd ../b && cd - && probe"), at("a"));
        assert_eq!(probed("cd - && probe"), vec![None], "only the shell knows");
        assert_eq!(probed("cd $X && probe"), vec![None]);
        let dirs = expand("cd $X && cat a.txt");
        assert_eq!(with_dirs(Path::new("/repo"), &dirs.invocations)[0].0, Path::new("/repo"));
    }

    #[test]
    fn lexical_cleaning_resolves_dots_without_the_filesystem() {
        assert_eq!(clean(Path::new("a/b/../c/./d")), Path::new("a/c/d"));
        assert_eq!(clean(Path::new("../x/../y")), Path::new("../y"));
        assert_eq!(clean(Path::new("a/../../x")), Path::new("../x"));
        assert_eq!(clean(Path::new("/a/../..")), Path::new("/"));
    }

    #[cfg(windows)]
    #[test]
    fn git_bash_drive_paths_become_windows_paths() {
        assert_eq!(resolve(Path::new("C:/x"), "/c/Users/me"), PathBuf::from("C:/Users/me"));
        assert_eq!(resolve(Path::new("C:/x"), "sub"), Path::new("C:/x").join("sub"));
    }
}
