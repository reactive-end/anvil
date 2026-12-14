//! The project boundary: which paths outside the repository an agent may still reach. Used by the
//! `PreToolUse` isolation guard and by the global memory filter, so a session in one repository
//! neither reads another project's folders nor is shown another project's memories.
//!
//! Inside the boundary: the repository, the OS temporary folder, Claude Code's own folder
//! (`~/.claude`, except the memories of other projects under `~/.claude/projects/`), toolchains and
//! package caches, system folders, the folders Claude Code was given with `additionalDirectories`,
//! and the user's `isolation.allow` list. Paths are compared lexically, ignoring case on Windows.

use std::path::{Component, Path, PathBuf};

use serde_json::Value;

use crate::config::AnvilConfig;
use crate::user_config::home_dir;

/// Folders under the home directory that hold toolchains, package caches, and editor extensions:
/// reading a dependency's source there is not reading another project.
const HOME_TOOL_DIRS: &[&str] = &[
    ".cargo",
    ".rustup",
    ".m2",
    ".gradle",
    ".npm",
    ".nvm",
    ".pnpm-store",
    ".yarn",
    ".bun",
    ".deno",
    ".pub-cache",
    ".dotnet",
    ".nuget",
    ".pyenv",
    ".konan",
    ".android",
    ".sdkman",
    ".jdks",
    ".cache",
    ".local/lib",
    ".local/share/virtualenvs",
    ".vscode/extensions",
    ".cursor/extensions",
    "go/pkg",
    "scoop",
    "Library/Caches",
    "Library/Android",
    "AppData/Local/Pub",
    "AppData/Local/pnpm",
    "AppData/Local/npm-cache",
    "AppData/Local/Yarn",
    "AppData/Local/pip",
    "AppData/Local/uv",
    "AppData/Local/Android",
    "AppData/Local/Programs",
    "AppData/Roaming/npm",
];
/// System folders on Unix-like systems (also how Git Bash names `/dev/null`).
const UNIX_SYSTEM_DIRS: &[&str] = &[
    "/usr",
    "/opt",
    "/etc",
    "/bin",
    "/sbin",
    "/lib",
    "/lib64",
    "/proc",
    "/sys",
    "/dev",
    "/var/lib",
    "/nix",
    "/snap",
    "/Library",
    "/System",
    "/Applications",
];
/// Unix scratch folders open to every session, next to the OS temp folder (`TMPDIR`, `%TEMP%`).
const UNIX_TEMP_DIRS: &[&str] = &["/tmp", "/var/tmp"];
/// Environment variables naming Windows system folders.
const WINDOWS_SYSTEM_VARS: &[&str] =
    &["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "SystemRoot", "ProgramData"];

/// The boundary of one repository.
#[derive(Debug, Clone)]
pub struct Isolation {
    root: PathBuf,
    allowed: Vec<PathBuf>,
    home: Option<PathBuf>,
    claude_dir: Option<PathBuf>,
    own_claude_project: Option<PathBuf>,
}

impl Isolation {
    /// The boundary of `root`, with the machine's folders and the repository's settings.
    pub fn for_repo(root: &Path, config: &AnvilConfig) -> Self {
        // Shared scratch folders agents write to whatever the OS temp folder is (Git Bash has them
        // on Windows too).
        let mut temps = vec![std::env::temp_dir()];
        temps.extend(UNIX_TEMP_DIRS.iter().map(PathBuf::from));
        let resolved: Vec<PathBuf> = temps.iter().filter_map(|t| t.canonicalize().ok()).collect();
        temps.extend(resolved);
        Self::with_machine(root, config, home_dir(), &temps)
    }

    /// Like [`Isolation::for_repo`] with an explicit home directory and temporary folders (tests).
    pub fn with_machine(
        root: &Path,
        config: &AnvilConfig,
        home: Option<PathBuf>,
        temps: &[PathBuf],
    ) -> Self {
        let root = normalize(root);
        let mut allowed: Vec<PathBuf> = temps.iter().map(|t| normalize(t)).collect::<Vec<_>>();
        allowed.extend(UNIX_SYSTEM_DIRS.iter().map(PathBuf::from));
        if cfg!(windows) {
            allowed.extend(
                WINDOWS_SYSTEM_VARS
                    .iter()
                    .filter_map(std::env::var_os)
                    .map(|dir| normalize(Path::new(&dir))),
            );
        }
        if let Some(home) = &home {
            allowed.extend(HOME_TOOL_DIRS.iter().map(|rel| normalize(&home.join(rel))));
        }
        for raw in &config.isolation.allow {
            if let Some(path) = resolve(&root, raw, home.as_deref()) {
                allowed.push(path);
            }
        }
        allowed.extend(additional_directories(&root, home.as_deref()));
        let claude_dir = home.as_ref().map(|h| normalize(&h.join(".claude")));
        let own_claude_project =
            claude_dir.as_ref().map(|dir| dir.join("projects").join(claude_project_name(&root)));
        Self { root, allowed, home, claude_dir, own_claude_project }
    }

    /// The repository root this boundary was built for.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The home directory, used to expand `~`.
    pub fn home(&self) -> Option<&Path> {
        self.home.as_deref()
    }

    /// Whether the agent may reach `path` (absolute, already resolved).
    pub fn allows(&self, path: &Path) -> bool {
        let path = normalize(path);
        if is_under(&path, &self.root) || self.allowed.iter().any(|dir| is_under(&path, dir)) {
            return true;
        }
        if let Some(claude) = &self.claude_dir
            && is_under(&path, claude)
        {
            let projects = claude.join("projects");
            return !is_under(&path, &projects)
                || path == projects
                || self.own_claude_project.as_ref().is_some_and(|own| is_under(&path, own));
        }
        // Dotfiles right in the home folder (`~/.gitconfig`) configure tools, not projects.
        self.home.as_ref().is_some_and(|home| {
            path.parent().is_some_and(|parent| same(parent, home))
                && path.file_name().is_some_and(|name| name.to_string_lossy().starts_with('.'))
                && !path.is_dir()
        })
    }

    /// Resolves `raw` as a shell or tool would from `base`; `None` when it holds a variable.
    pub fn resolve(&self, base: &Path, raw: &str) -> Option<PathBuf> {
        resolve(base, raw, self.home.as_deref())
    }

    /// Absolute paths named in `text` (Windows `C:\...`, Git Bash `/c/...`, `~/...`, and Unix paths
    /// under a home folder) that fall outside the boundary.
    pub fn foreign_paths_in(&self, text: &str) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for word in text.split(|c: char| {
            c.is_whitespace() || matches!(c, '`' | '"' | '\'' | '(' | ')' | ',' | ';')
        }) {
            let word = word.trim_end_matches(['.', ':']);
            if !looks_absolute(word) {
                continue;
            }
            if let Some(path) = self.resolve(&self.root, word)
                && !self.allows(&path)
                && !out.contains(&path)
            {
                out.push(path);
            }
        }
        out
    }
}

/// The name Claude Code gives a project's folder under `~/.claude/projects/`: the path with every
/// character that is not an ASCII letter or digit replaced by `-`.
pub fn claude_project_name(root: &Path) -> String {
    let text = root.to_string_lossy();
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
    text.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}

fn looks_absolute(word: &str) -> bool {
    let bytes = word.as_bytes();
    let drive = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/');
    drive
        || word.starts_with("~/")
        || word.starts_with("/home/")
        || word.starts_with("/Users/")
        || git_bash_drive(word).is_some()
}

/// `/c/Users/x` as Git Bash writes `C:/Users/x`.
fn git_bash_drive(raw: &str) -> Option<String> {
    let rest = raw.strip_prefix('/')?;
    let mut chars = rest.chars();
    let letter = chars.next().filter(char::is_ascii_alphabetic)?;
    let tail = chars.as_str();
    (tail.is_empty() || tail.starts_with('/'))
        .then(|| format!("{}:/{}", letter.to_ascii_uppercase(), tail.trim_start_matches('/')))
}

/// Resolves `raw` from `base`: quotes stripped, `~` expanded, Git Bash drives translated on Windows,
/// `.` and `..` folded. `None` when the path holds a variable (`$X`, `%X%`) whose value is unknown.
pub fn resolve(base: &Path, raw: &str, home: Option<&Path>) -> Option<PathBuf> {
    let cleaned = raw.trim().trim_matches(['"', '\'']);
    if cleaned.is_empty() || cleaned.contains('$') || cleaned.matches('%').count() >= 2 {
        return None;
    }
    let expanded: PathBuf = if cleaned == "~" {
        home?.to_path_buf()
    } else if let Some(rest) = cleaned.strip_prefix("~/").or_else(|| cleaned.strip_prefix("~\\")) {
        home?.join(rest)
    } else if cfg!(windows)
        && let Some(drive) = git_bash_drive(cleaned)
    {
        PathBuf::from(drive)
    } else {
        let path = Path::new(cleaned);
        if path.is_absolute() || path.has_root() { path.to_path_buf() } else { base.join(path) }
    };
    Some(normalize(&expanded))
}

/// Folds `.` and `..` and drops the `\\?\` prefix, without touching the disk.
pub fn normalize(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text).replace('\\', "/");
    let mut out = PathBuf::new();
    for component in Path::new(&text).components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn key(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let text = text.trim_end_matches('/').to_owned();
    if cfg!(windows) { text.to_lowercase() } else { text }
}

fn same(a: &Path, b: &Path) -> bool {
    key(a) == key(b)
}

/// `path` is `dir` or inside it.
fn is_under(path: &Path, dir: &Path) -> bool {
    let (path, dir) = (key(path), key(dir));
    !dir.is_empty() && (path == dir || path.starts_with(&format!("{dir}/")))
}

/// `permissions.additionalDirectories` of the project, local, and user Claude Code settings.
fn additional_directories(root: &Path, home: Option<&Path>) -> Vec<PathBuf> {
    let mut files =
        vec![root.join(".claude/settings.json"), root.join(".claude/settings.local.json")];
    if let Some(home) = home {
        files.push(home.join(".claude/settings.json"));
    }
    files
        .iter()
        .filter_map(|file| std::fs::read_to_string(file).ok())
        .filter_map(|text| serde_json::from_str::<Value>(&text).ok())
        .flat_map(|json| {
            json["permissions"]["additionalDirectories"]
                .as_array()
                .map(|dirs| {
                    dirs.iter().filter_map(Value::as_str).map(str::to_owned).collect::<Vec<_>>()
                })
                .unwrap_or_default()
        })
        .filter_map(|dir| resolve(root, &dir, home))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boundary(root: &Path, home: &Path, allow: &[&str]) -> Isolation {
        let mut config = AnvilConfig::default();
        config.isolation.allow = allow.iter().map(|s| (*s).to_owned()).collect();
        Isolation::with_machine(root, &config, Some(home.to_path_buf()), &[])
    }

    #[test]
    fn the_repository_and_the_machine_folders_are_inside_other_projects_are_not() {
        let home = tempfile::tempdir().unwrap();
        let root = home.path().join("work/shop");
        std::fs::create_dir_all(&root).unwrap();
        let b = boundary(&root, home.path(), &[]);
        let inside = |raw: &str| b.resolve(&root, raw).is_some_and(|p| b.allows(&p));
        assert!(inside("src/app.ts"));
        assert!(inside("./src/../README.md"));
        assert!(inside("/dev/null"));
        assert!(inside("~/.cargo/registry/src/serde/lib.rs"));
        assert!(inside("~/.gitconfig"));
        assert!(inside("~/.claude/CLAUDE.md"));
        assert!(inside(&format!(
            "~/.claude/projects/{}/memory/MEMORY.md",
            claude_project_name(&root)
        )));

        assert!(!inside("../billing/src/login.ts"), "a sibling project");
        assert!(!inside("~/work/billing"));
        assert!(
            !inside("~/.claude/projects/C--work-billing/memory/MEMORY.md"),
            "another project's memory"
        );
        assert!(b.resolve(&root, "$HOME/work/billing").is_none(), "a variable is unknown");

        let temp = std::env::temp_dir();
        let real = Isolation::for_repo(&root, &AnvilConfig::default());
        assert!(real.allows(&temp.join("x.log")), "the OS temporary folder");
    }

    #[test]
    fn the_user_allow_list_and_claude_additional_directories_widen_it() {
        let home = tempfile::tempdir().unwrap();
        let root = home.path().join("work/shop");
        std::fs::create_dir_all(root.join(".claude")).unwrap();
        std::fs::write(
            root.join(".claude/settings.local.json"),
            r#"{"permissions":{"additionalDirectories":["../shared-ui"]}}"#,
        )
        .unwrap();
        let b = boundary(&root, home.path(), &["../billing/docs"]);
        let inside = |raw: &str| b.resolve(&root, raw).is_some_and(|p| b.allows(&p));
        assert!(inside("../billing/docs/api.md"));
        assert!(!inside("../billing/src/login.ts"));
        assert!(inside("../shared-ui/button.tsx"));
    }

    #[test]
    fn text_names_the_paths_of_other_projects() {
        // In prose only home-like absolute paths count on Unix (`/api/users` is not a folder), so
        // the home is written out rather than a temporary folder under `/tmp`.
        let home = PathBuf::from(if cfg!(windows) { r"C:\Users\someone" } else { "/home/someone" });
        let root = home.join("work/shop");
        let b = boundary(&root, &home, &[]);
        let other = home.join("work/billing/src/auth.ts");
        let text = format!("The login lives in {} and uses JWT.", other.display());
        assert_eq!(b.foreign_paths_in(&text).len(), 1, "{text}");
        let own = format!("See {} for the config.", root.join("src/config.ts").display());
        assert!(b.foreign_paths_in(&own).is_empty(), "{own}");
        assert!(b.foreign_paths_in("Install the JDK and set JAVA_HOME").is_empty());
    }

    #[test]
    fn claude_names_a_project_folder_by_its_path() {
        assert_eq!(
            claude_project_name(Path::new(r"C:\Development\Trabajo y Hobbys\anvil")),
            "C--Development-Trabajo-y-Hobbys-anvil"
        );
    }
}
