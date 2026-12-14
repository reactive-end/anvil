//! `PreToolUse` isolation guard: keeps the agent inside its own repository. A file tool, a shell
//! command that reads, lists, searches, copies, or changes into a folder, or a filesystem MCP tool
//! whose path falls outside the project boundary ([`anvil_core::isolation`]) asks the user, or is
//! refused while safe mode is off (Anvil then never asks) or `isolation.mode` is `deny`.

use std::path::{Path, PathBuf};

use anvil_adapters::contract::{HookOutcome, NormalizedHookInput};
use anvil_core::config::AnvilConfig;
use anvil_core::config::isolation::IsolationMode;
use anvil_core::isolation::Isolation;
use anvil_core::safe_mode;
use serde_json::Value;

use crate::payload::{
    extract_command_field, is_within_root, paths_equal, resolve_hook_root, strip_tool_namespace,
};
use crate::shell::command_name;
use crate::shell::expand::{Expansion, Invocation, expand, expand_posix, expand_powershell};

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
    "jq",
    "nl",
    "od",
    "xxd",
    "strings",
    "file",
    "stat",
    "diff",
    "cmp",
    "sed",
    "awk",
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
    "code",
    "vim",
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
/// Searchers whose first operand is the pattern, not a path.
const PATTERN_FIRST: &[&str] =
    &["grep", "rg", "egrep", "fgrep", "ag", "ack", "tgrep", "findstr", "select-string", "sls"];
/// Options whose value is the pattern (the operands are then all paths).
const PATTERN_OPTIONS: &[&str] = &["-e", "--regexp", "-f", "--file", "-pattern"];

/// Asks, refuses, or lets the call through (`None`) by where its paths lead.
///
/// The boundary is the session's repository (the payload's `cwd`), not `root`: a hook routes a call
/// on a file to the initialized repository holding that file (for umbrella workspaces), so a read of
/// a sibling project that also runs Anvil arrives with that project as `root`.
pub fn check_isolation(
    root: &Path,
    config: &AnvilConfig,
    input: &NormalizedHookInput,
) -> Option<HookOutcome> {
    let session_root = resolve_hook_root(root, input.cwd.as_deref());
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
    let base = working_dir(root, input);
    let outside: Vec<PathBuf> = candidate_paths(input)
        .iter()
        .filter_map(|raw| boundary.resolve(&base, raw))
        .filter(|path| !boundary.allows(path))
        .collect();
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

/// The hook's working directory when it lies inside the repository, else the repository root.
fn working_dir(root: &Path, input: &NormalizedHookInput) -> PathBuf {
    input
        .cwd
        .as_deref()
        .map(PathBuf::from)
        .filter(|cwd| is_within_root(root, cwd))
        .unwrap_or_else(|| root.to_path_buf())
}

/// Raw path operands of the call: tool path fields, or the operands of path-taking shell programs.
fn candidate_paths(input: &NormalizedHookInput) -> Vec<String> {
    let name = input.tool_name.as_deref().unwrap_or_default();
    let tool_input = input.tool_input.as_ref();
    if let Some((server, _)) = name.strip_prefix("mcp__").and_then(|rest| rest.split_once("__")) {
        let server = server.to_ascii_lowercase();
        return if FILESYSTEM_SERVERS.iter().any(|s| server.contains(s)) {
            path_fields(tool_input)
        } else {
            Vec::new()
        };
    }
    let bare = strip_tool_namespace(Some(name)).unwrap_or_default();
    if FILE_TOOLS.contains(&bare) {
        return path_fields(tool_input);
    }
    match extract_command_field(tool_input) {
        Some((_, cmd)) => shell_paths(&expansion(bare, cmd)),
        None => Vec::new(),
    }
}

fn expansion(tool: &str, cmd: &str) -> Expansion {
    match tool {
        "Bash" => expand_posix(cmd),
        "PowerShell" => expand_powershell(cmd),
        _ => expand(cmd),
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

fn shell_paths(expansion: &Expansion) -> Vec<String> {
    let mut out = Vec::new();
    for inv in &expansion.invocations {
        out.extend(inv.outputs.iter().cloned());
        out.extend(inv.inputs.iter().cloned());
        let name = command_name(&inv.name);
        if name == "git" {
            out.extend(git_dirs(inv));
        } else if PATH_COMMANDS.contains(&name.as_str()) || PATTERN_FIRST.contains(&name.as_str()) {
            out.extend(operands(&name, inv).into_iter().filter(|arg| looks_like_path(arg)));
        }
    }
    out
}

/// The folders `git -C <dir>` works in.
fn git_dirs(inv: &Invocation) -> Vec<String> {
    inv.args.windows(2).filter(|w| w[0] == "-C").map(|w| w[1].clone()).collect()
}

/// Non-option arguments, without a searcher's pattern.
fn operands(name: &str, inv: &Invocation) -> Vec<String> {
    let mut words: Vec<String> = inv.args.iter().filter(|a| !a.starts_with('-')).cloned().collect();
    let pattern_in_option =
        inv.args.iter().any(|a| PATTERN_OPTIONS.contains(&a.to_ascii_lowercase().as_str()));
    if PATTERN_FIRST.contains(&name) && !pattern_in_option && !words.is_empty() {
        words.remove(0);
    }
    words
}

/// Text that names a file or folder rather than a word, flag value, or URL.
fn looks_like_path(arg: &str) -> bool {
    let arg = arg.trim().trim_matches(['"', '\'']);
    if arg.is_empty() || arg.contains("://") {
        return false;
    }
    let bytes = arg.as_bytes();
    let drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    drive || arg.starts_with(['.', '~', '/', '\\']) || arg.contains(['/', '\\'])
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
        let boundary = Isolation::with_machine(root, &AnvilConfig::default(), None, &[]);
        let base = working_dir(root, input);
        candidate_paths(input)
            .iter()
            .filter_map(|raw| boundary.resolve(&base, raw))
            .filter(|p| !boundary.allows(p))
            .collect()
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
