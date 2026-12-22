//! `PreToolUse` isolation guard: keeps the agent inside its own repository. A file tool, a shell
//! command that reads, lists, searches, copies, or changes into a folder, or a filesystem MCP tool
//! whose path falls outside the project boundary ([`anvil_core::isolation`]) asks the user, or is
//! refused while safe mode is off (Anvil then never asks) or `isolation.mode` is `deny`.

mod operands;

use std::path::{Path, PathBuf};

use anvil_adapters::contract::{HookOutcome, NormalizedHookInput};
use anvil_core::config::AnvilConfig;
use anvil_core::config::isolation::IsolationMode;
use anvil_core::isolation::Isolation;
use anvil_core::safe_mode;
use serde_json::Value;

use operands::{operands, takes_pattern, working_folders};

use crate::payload::{extract_command_field, paths_equal, session_root, strip_tool_namespace};
use crate::shell::command_name;
use crate::shell::dirs::with_directories;
use crate::shell::expand::{Expansion, expand_for_tool};
use crate::shell::writes::raw_writes;

/// File tools of Claude Code and Antigravity that take a path.
const FILE_TOOLS: &[&str] = &[
    "Read",
    "Write",
    "Edit",
    "MultiEdit",
    "NotebookEdit",
    "NotebookRead",
    "Grep",
    "Glob",
    "LS",
    "view_file",
    "read_file",
    "view_file_outline",
    "view_code_item",
    "write_to_file",
    "replace_file_content",
    "multi_replace_file_content",
    "grep_search",
    "find_by_name",
    "list_dir",
];
/// Input fields that hold a path.
const PATH_KEYS: &[&str] = &[
    "file_path",
    "path",
    "notebook_path",
    "paths",
    "directory",
    "SearchPath",
    "SearchDirectory",
    "DirectoryPath",
    "AbsolutePath",
    "TargetFile",
    "File",
];
/// MCP servers that read and write the local disk.
const FILESYSTEM_SERVERS: &[&str] = &["filesystem", "desktop-commander", "desktop_commander"];
/// Shell programs whose operands are paths they read, list, copy, open, or run.
const PATH_COMMANDS: &[&str] = &[
    "cat",
    "type",
    "get-content",
    "gc",
    "head",
    "tail",
    "less",
    "more",
    "bat",
    "wc",
    "nl",
    "tac",
    "sort",
    "uniq",
    "cut",
    "od",
    "md5sum",
    "sha1sum",
    "sha256sum",
    "get-filehash",
    "xxd",
    "strings",
    "file",
    "stat",
    "diff",
    "cmp",
    "ls",
    "dir",
    "gci",
    "get-childitem",
    "tree",
    "find",
    "fd",
    "fdfind",
    "du",
    "get-item",
    "gi",
    "test-path",
    "resolve-path",
    "cp",
    "copy",
    "copy-item",
    "xcopy",
    "robocopy",
    "rsync",
    "mv",
    "move",
    "move-item",
    "cd",
    "pushd",
    "set-location",
    "sl",
    "chdir",
    "ln",
    "source",
    ".",
    "start",
    "open",
    "xdg-open",
    "explorer",
    "invoke-item",
    "ii",
    "code",
    "vi",
    "vim",
    "nvim",
    "nano",
    "notepad",
    "tar",
    "zip",
    "unzip",
    "7z",
    "node",
    "python",
    "python3",
    "py",
    "deno",
    "bun",
    "ruby",
    "php",
    "bash",
    "sh",
    "pwsh",
    "powershell",
];

/// Asks, refuses, or lets the call through (`None`) by where its paths lead.
///
/// The boundary is the session's project ([`session_root`]), not `root`: a hook routes a call on a
/// file to the initialized repository holding that file (for umbrella workspaces), so a read of a
/// sibling project that also runs Anvil arrives with that project as `root`. Safe mode is read there
/// too, where the user switched it.
pub fn check_isolation(
    root: &Path,
    config: &AnvilConfig,
    input: &NormalizedHookInput,
) -> Option<HookOutcome> {
    let session_root = session_root(root, input.cwd.as_deref());
    let session_config;
    let config = if paths_equal(&session_root, root) {
        config
    } else {
        session_config = AnvilConfig::load_or_default(&session_root).unwrap_or_default();
        &session_config
    };
    if config.isolation.mode == IsolationMode::Off {
        return None;
    }
    decide(&Isolation::for_repo(&session_root, config), config.isolation.mode, input)
}

fn decide(
    boundary: &Isolation,
    mode: IsolationMode,
    input: &NormalizedHookInput,
) -> Option<HookOutcome> {
    let root = boundary.root();
    let outside = outside_paths(boundary, input);
    let first = outside.first()?;
    let reason = format!(
        "Isolation: `{}` is outside this project ({}). Anvil keeps the agent inside its repository so it does not read or change other projects; if the user wants this folder, they add it to `isolation.allow` in `.harness/config.json`.",
        first.display(),
        root.display()
    );
    let ask = mode == IsolationMode::Ask && safe_mode::is_enabled(root);
    Some(if ask {
        HookOutcome::ask(reason)
    } else {
        HookOutcome::deny(format!(
            "{reason} Anvil refuses it: go on without that folder, or leave the step to the user."
        ))
    })
}

/// A path the call names, and the directory it is relative to.
struct Candidate {
    /// Relative to the session's directory (empty: that one) or absolute; `None` after a `cd` to a
    /// place only the shell knows.
    dir: Option<String>,
    raw: String,
}

impl Candidate {
    fn at_session(raw: String) -> Self {
        Self { dir: Some(String::new()), raw }
    }

    fn resolve(&self, boundary: &Isolation, base: &Path) -> Option<PathBuf> {
        match self.dir.as_deref() {
            Some("") => boundary.resolve(base, &self.raw),
            Some(dir) => boundary.resolve(&boundary.resolve(base, dir)?, &self.raw),
            None => is_rooted(&self.raw).then(|| boundary.resolve(base, &self.raw)).flatten(),
        }
    }
}

/// The paths of the call that fall outside `boundary`.
fn outside_paths(boundary: &Isolation, input: &NormalizedHookInput) -> Vec<PathBuf> {
    // The shell keeps the folder an earlier command moved to, which may be a scratch folder.
    let cwd = input.cwd.as_deref().map(PathBuf::from).filter(|cwd| boundary.allows(cwd));
    let base = cwd.unwrap_or_else(|| boundary.root().to_path_buf());
    candidate_paths(input)
        .iter()
        .filter_map(|candidate| candidate.resolve(boundary, &base))
        .filter(|path| !boundary.allows(path))
        .collect()
}

/// The paths the call names: tool path fields, or what shell programs read, write, or work in.
fn candidate_paths(input: &NormalizedHookInput) -> Vec<Candidate> {
    let name = input.tool_name.as_deref().unwrap_or_default();
    let tool_input = input.tool_input.as_ref();
    if let Some((server, _)) = name.strip_prefix("mcp__").and_then(|rest| rest.split_once("__")) {
        let server = server.to_ascii_lowercase();
        return if FILESYSTEM_SERVERS.iter().any(|s| server.contains(s)) {
            path_fields(tool_input).into_iter().map(Candidate::at_session).collect()
        } else {
            Vec::new()
        };
    }
    let bare = strip_tool_namespace(Some(name)).unwrap_or_default();
    if FILE_TOOLS.contains(&bare) {
        return path_fields(tool_input).into_iter().map(Candidate::at_session).collect();
    }
    match extract_command_field(tool_input) {
        Some((_, cmd)) => shell_paths(&expand_for_tool(bare, cmd)),
        None => Vec::new(),
    }
}

fn path_fields(tool_input: Option<&Value>) -> Vec<String> {
    let Some(obj) = tool_input.and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (key, value) in obj {
        if !PATH_KEYS.iter().any(|k| k.eq_ignore_ascii_case(key)) {
            continue;
        }
        match value {
            Value::String(text) if !text.trim().is_empty() => out.push(text.clone()),
            Value::Array(items) => {
                out.extend(items.iter().filter_map(Value::as_str).map(str::to_owned));
            }
            _ => {}
        }
    }
    out
}

fn shell_paths(expansion: &Expansion) -> Vec<Candidate> {
    let mut out = Vec::new();
    for (inv, dir) in with_directories(&expansion.invocations) {
        let name = command_name(&inv.name);
        let mut paths: Vec<String> = inv.outputs.iter().chain(&inv.inputs).cloned().collect();
        let mut named = raw_writes(inv);
        named.extend(working_folders(&name, &inv.args));
        if PATH_COMMANDS.contains(&name.as_str()) || takes_pattern(&name) {
            named.extend(operands(&name, inv));
        }
        paths.extend(named.into_iter().filter(|path| looks_like_path(path)));
        out.extend(paths.into_iter().map(|raw| Candidate { dir: dir.clone(), raw }));
    }
    out
}

/// Text that names a file or folder rather than a word, flag value, or URL.
fn looks_like_path(arg: &str) -> bool {
    let arg = arg.trim().trim_matches(['"', '\'']);
    if arg.is_empty() || arg.contains("://") {
        return false;
    }
    is_rooted(arg) || arg.starts_with('.') || arg.contains(['/', '\\'])
}

/// A path that means the same wherever the command runs.
fn is_rooted(arg: &str) -> bool {
    let bytes = arg.trim().trim_matches(['"', '\'']).as_bytes();
    let drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    drive || bytes.first().is_some_and(|b| matches!(b, b'~' | b'/' | b'\\'))
}

#[cfg(test)]
mod tests {
    use anvil_adapters::claude_code;
    use anvil_adapters::contract::{HookEvent, PermissionAction};
    use serde_json::json;

    use super::*;

    fn call(root: &Path, tool: &str, tool_input: Value) -> NormalizedHookInput {
        let payload = json!({
            "session_id": "s1",
            "cwd": root.to_string_lossy(),
            "tool_name": tool,
            "tool_input": tool_input,
        });
        claude_code::parse_input(&payload.to_string(), Some(HookEvent::PreToolUse)).unwrap()
    }

    /// A repository next to a sibling project, both outside the OS temporary folder's rules
    /// because the boundary is checked with an explicit, empty list of temporary folders.
    fn layout() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("shop");
        let other = dir.path().join("billing");
        std::fs::create_dir_all(root.join(".harness")).unwrap();
        std::fs::create_dir_all(other.join("src")).unwrap();
        std::fs::write(other.join("src/login.ts"), "export const login = 1;\n").unwrap();
        (dir, root, other)
    }

    fn outside(root: &Path, input: &NormalizedHookInput) -> Vec<PathBuf> {
        outside_paths(&Isolation::with_machine(root, &AnvilConfig::default(), None, &[]), input)
    }

    #[test]
    fn programs_that_write_or_work_outside_the_project_are_caught() {
        let (_dir, root, _other) = layout();
        for cmd in [
            "rm -f ../billing/src/login.ts",
            "touch ../billing/x",
            "mkdir -p ../billing/new/dir",
            "echo x | tee ../billing/x",
            "truncate -s 0 ../billing/src/login.ts",
            "chmod -R 777 ../billing",
            "ln -s ../billing link",
            "git clone https://example.com/a.git ../clone",
            "git --git-dir ../billing/.git log",
            "git --work-tree=../billing status",
            "git -C src/../.. log",
            "curl -o ../billing/x https://example.com/x",
            "npm --prefix ../billing install",
            "pnpm -C ../billing test",
            "cargo test --manifest-path ../billing/Cargo.toml",
            "make -C ../billing",
            "terraform -chdir=../billing plan",
            "mkdir -p src && cd src && cat ../../billing/src/login.ts",
            "(cd src && ls) && cat ../billing/src/login.ts",
        ] {
            let input = call(&root, "Bash", json!({ "command": cmd }));
            assert!(!outside(&root, &input).is_empty(), "{cmd}");
        }
    }

    #[test]
    fn relative_paths_follow_the_cd_before_them() {
        let (dir, root, _other) = layout();
        let scratch = dir.path().join("scratch");
        std::fs::create_dir_all(scratch.join("copy")).unwrap();
        let boundary = Isolation::with_machine(
            &root,
            &AnvilConfig::default(),
            None,
            std::slice::from_ref(&scratch),
        );
        let caught = |cwd: &Path, cmd: &str| {
            !outside_paths(&boundary, &call(cwd, "Bash", json!({ "command": cmd }))).is_empty()
        };
        let folder = scratch.to_string_lossy().replace('\\', "/");
        for cmd in [
            format!("cd {folder}/copy && cp a.json ../out/b.json"),
            format!("cd {folder}/copy; cat ../file.txt"),
            format!("pushd {folder}/copy && ls .. && popd && ls src"),
            "cd src && cat ../package.json".to_owned(),
            "cd $BUILD && cat ../x.txt".to_owned(),
            "python3 - <<'EOF'\nopen('a.txt', 'w').write('cat ../billing/x')\nEOF".to_owned(),
        ] {
            assert!(!caught(&root, &cmd), "{cmd}");
        }
        assert!(!caught(&scratch.join("copy"), "cat ../file.txt"), "the shell is still there");
        assert!(caught(&root, &format!("cd {folder}/copy && cat ../../billing/x")));
        assert!(caught(&root, "cd $BUILD && cat /elsewhere/x.txt"));
    }

    #[test]
    fn file_tools_and_shell_readers_that_leave_the_project_are_caught() {
        let (_dir, root, other) = layout();
        let login = other.join("src/login.ts");
        for input in [
            call(&root, "Read", json!({ "file_path": login.to_string_lossy() })),
            call(&root, "Grep", json!({ "pattern": "login", "path": "../billing" })),
            call(&root, "Glob", json!({ "pattern": "**/*.ts", "path": other.to_string_lossy() })),
            call(&root, "Bash", json!({ "command": "cat ../billing/src/login.ts" })),
            call(&root, "Bash", json!({ "command": "grep -rn login ../billing/src" })),
            call(&root, "Bash", json!({ "command": "ls .. && cd ../billing && cat src/login.ts" })),
            call(&root, "Bash", json!({ "command": "git -C ../billing log --oneline" })),
            call(&root, "Bash", json!({ "command": "sed -n '/a/p' ../billing/src/login.ts" })),
            call(&root, "Bash", json!({ "command": "jq . ../billing/package.json" })),
            call(&root, "Bash", json!({ "command": "rg --files ../billing" })),
            call(
                &root,
                "PowerShell",
                json!({ "command": "Get-Content ..\\billing\\src\\login.ts" }),
            ),
            call(&root, "mcp__filesystem__read_file", json!({ "path": login.to_string_lossy() })),
        ] {
            assert!(!outside(&root, &input).is_empty(), "{input:?}");
        }
    }

    #[test]
    fn work_inside_the_project_and_plain_commands_pass() {
        let (_dir, root, _other) = layout();
        for input in [
            call(&root, "Read", json!({ "file_path": root.join("src/app.ts").to_string_lossy() })),
            call(&root, "Grep", json!({ "pattern": "/api/v1/login" })),
            call(&root, "Bash", json!({ "command": "grep -rn \"/api/v1\" src" })),
            call(&root, "Bash", json!({ "command": "cargo test 2>/dev/null | head -5" })),
            call(&root, "Bash", json!({ "command": "curl -s https://example.com/a/b" })),
            call(&root, "Bash", json!({ "command": "cat \"$HOME/notes.txt\"" })),
            call(&root, "Bash", json!({ "command": "npm run build" })),
            call(&root, "Bash", json!({ "command": "sed -n '/^# A/,/^# B/p' notes.md" })),
            call(&root, "Bash", json!({ "command": "awk -F : '/root/{n++} END{print n}' x" })),
            call(&root, "Bash", json!({ "command": "grep -rn -A 3 '/api' src" })),
            call(&root, "PowerShell", json!({ "command": "findstr /s /i login *.ts" })),
            call(&root, "PowerShell", json!({ "command": "cmd /c \"dir /s /b src\"" })),
            call(&root, "mcp__github__get_file_contents", json!({ "path": "/docs/x.md" })),
        ] {
            assert!(outside(&root, &input).is_empty(), "{input:?}: {:?}", outside(&root, &input));
        }
    }

    #[test]
    fn the_guard_asks_or_refuses_and_can_be_turned_off() {
        let (_dir, root, other) = layout();
        let read = call(
            &root,
            "Read",
            json!({ "file_path": other.join("src/login.ts").to_string_lossy() }),
        );
        let boundary = |config: &AnvilConfig| Isolation::with_machine(&root, config, None, &[]);
        let config = AnvilConfig::default();
        let outcome = decide(&boundary(&config), IsolationMode::Ask, &read).expect("caught");
        assert!(matches!(outcome.action, PermissionAction::Ask | PermissionAction::Deny));
        assert!(outcome.reason.unwrap().contains("isolation.allow"));
        let denied = decide(&boundary(&config), IsolationMode::Deny, &read).expect("caught");
        assert_eq!(denied.action, PermissionAction::Deny);

        let mut off = AnvilConfig::default();
        off.isolation.mode = IsolationMode::Off;
        assert!(check_isolation(&root, &off, &read).is_none());

        let mut allowed = AnvilConfig::default();
        allowed.isolation.allow = vec!["../billing".to_owned()];
        assert!(decide(&boundary(&allowed), IsolationMode::Ask, &read).is_none());
    }
}
