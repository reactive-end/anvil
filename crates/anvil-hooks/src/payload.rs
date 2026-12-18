//! Hook stdin/tool-input extraction and tool classification helpers for `anvil hook`.

use std::path::{Path, PathBuf};

use anvil_adapters::contract::NormalizedHookInput;
use anvil_core::fs_util::relativize_path;
use anvil_core::git;
use anvil_graph::model::CodeGraph;
use serde_json::Value;

const SHELL_METACHARS: &[&str] = &["&&", "||", "|", ";", ">", "<", "$(", "`", "\n", "\r"];
const FILE_PATH_KEYS: &[&str] = &[
    "Path",
    "TargetFile",
    "file_path",
    "notebook_path",
    "path",
    "AbsolutePath",
    "target_file",
    "filePath",
    "FilePath",
];

/// Resolves `(effective_root, fallback_workspace_root)` for a hook invocation.
/// When a tool payload targets a file inside an initialized subproject or external repository
/// (e.g. `centinela-ia-movil` while the IDE is open in `centinela/`), hooks route directly to
/// that target project while remembering the umbrella workspace for pending prompt handoff.
pub fn resolve_hook_targets(
    default_root: &Path,
    cwd: Option<&str>,
    tool_input: Option<&Value>,
) -> (PathBuf, Option<PathBuf>) {
    let cwd_root = resolve_hook_root(default_root, cwd);
    if let Some(target_file) = extract_target_file_path(tool_input, &cwd_root)
        && let Some(start_dir) = find_existing_ancestor(&target_file)
        && let Some(file_root) = find_initialized_root_upward(start_dir)
        && !paths_equal(&file_root, &cwd_root)
    {
        return (file_root, Some(cwd_root));
    }
    (cwd_root, None)
}

fn find_existing_ancestor(path: &Path) -> Option<&Path> {
    path.ancestors().find(|p| p.is_dir())
}

/// The hook's working directory when it lies inside the repository, else the repository root.
pub fn working_dir(root: &Path, input: &NormalizedHookInput) -> PathBuf {
    input
        .cwd
        .as_deref()
        .map(PathBuf::from)
        .filter(|cwd| is_within_root(root, cwd))
        .unwrap_or_else(|| root.to_path_buf())
}

/// Where Claude Code was opened for the session: it sets this for every hook and MCP server.
const PROJECT_DIR_ENV: &str = "CLAUDE_PROJECT_DIR";

/// The project the session belongs to: the folder the host opened it in (`CLAUDE_PROJECT_DIR`),
/// else the hook's `cwd`. Claude Code reports the shell's current folder as `cwd`, so after a `cd`
/// into one repository of an umbrella folder `cwd` alone would shrink the project to that one.
pub fn session_root(default_root: &Path, cwd: Option<&str>) -> PathBuf {
    let project_dir = std::env::var_os(PROJECT_DIR_ENV).map(PathBuf::from);
    session_root_from(default_root, cwd, project_dir.as_deref())
}

/// [`session_root`] with the host's project folder given.
pub fn session_root_from(
    default_root: &Path,
    cwd: Option<&str>,
    project_dir: Option<&Path>,
) -> PathBuf {
    match project_dir.filter(|dir| dir.is_dir()) {
        Some(dir) => resolve_hook_root(default_root, Some(&dir.to_string_lossy())),
        None => resolve_hook_root(default_root, cwd),
    }
}

/// Resolves the effective repository root from a hook's `cwd` field, supporting non-git umbrella
/// workspaces that hold `.harness/`.
pub fn resolve_hook_root(default_root: &Path, cwd: Option<&str>) -> PathBuf {
    let Some(raw) = cwd.map(str::trim).filter(|s| !s.is_empty()) else {
        return default_root.to_path_buf();
    };
    let path = PathBuf::from(raw);
    if !path.is_dir() {
        return default_root.to_path_buf();
    }
    if path.join(".harness").is_dir() {
        return path;
    }
    find_initialized_root_upward(&path).or_else(|| git::repo_root(&path).ok()).unwrap_or(path)
}

fn find_initialized_root_upward(start: &Path) -> Option<PathBuf> {
    start.ancestors().find(|dir| dir.join(".harness").is_dir()).map(Path::to_path_buf)
}

pub(crate) fn paths_equal(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => a == b,
    }
}

fn extract_raw_file_path(tool_input: Option<&Value>) -> Option<&str> {
    let obj = tool_input?.as_object()?;
    for key in FILE_PATH_KEYS {
        if let Some(val) = obj.get(*key).and_then(Value::as_str) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
    }
    for (k, v) in obj {
        if let Some(val) = v.as_str()
            && FILE_PATH_KEYS.iter().any(|cand| cand.eq_ignore_ascii_case(k))
        {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
    }
    None
}

pub fn extract_target_file_path(tool_input: Option<&Value>, cwd_root: &Path) -> Option<PathBuf> {
    let raw = extract_raw_file_path(tool_input)?;
    let p = PathBuf::from(raw);
    if p.is_absolute() { Some(p) } else { Some(cwd_root.join(p)) }
}

/// Checks loop-guard continuation flags across Antigravity and Claude Code `Stop` payloads.
pub fn is_continuation_active(raw_json: &str) -> bool {
    let Ok(val) = serde_json::from_str::<Value>(raw_json) else {
        return false;
    };
    ["continuationActive", "continuation_active", "stop_hook_active"]
        .iter()
        .any(|k| val.get(*k).and_then(Value::as_bool) == Some(true))
}

/// Returns `true` when the turn has not really ended, so no `Stop` gate applies (Antigravity's
/// `TERMINAL_STEP_TYPE`, or non-idle `fullyIdle == false` turns).
pub fn is_unfinished_stop(raw_json: &str) -> bool {
    let Ok(val) = serde_json::from_str::<Value>(raw_json) else {
        return false;
    };
    val.get("terminationReason").and_then(Value::as_str) == Some("TERMINAL_STEP_TYPE")
        || val.get("fullyIdle").and_then(Value::as_bool) == Some(false)
}

/// Extracts `(field_key, trimmed_command)` from a `PreToolUse` / `PostToolUse` `tool_input`.
pub fn extract_command_field(tool_input: Option<&Value>) -> Option<(&'static str, &str)> {
    let obj = tool_input?.as_object()?;
    ["CommandLine", "command", "cmd"]
        .into_iter()
        .find_map(|k| obj.get(k).and_then(Value::as_str).map(|s| (k, s.trim())))
}

/// Returns `true` if a command contains shell chaining, piping, or redirection metacharacters.
pub fn contains_shell_metacharacters(cmd: &str) -> bool {
    SHELL_METACHARS.iter().any(|meta| cmd.contains(meta))
}

/// Returns `true` if a simple shell command should be transparently wrapped with `anvil run --`.
pub fn should_wrap_with_anvil_run(cmd: &str) -> bool {
    let trimmed = cmd.trim();
    if trimmed.is_empty() || contains_shell_metacharacters(trimmed) || trimmed.contains("anvil run")
    {
        return false;
    }
    let tokens = split_shell_tokens(trimmed);
    let Some(first) = tokens.first() else {
        return false;
    };
    let prog = normalize_bin_name(first);
    if prog == "anvil" {
        return false;
    }
    let rest: Vec<String> = tokens[1..].iter().map(|t| normalize_bin_name(t)).collect();
    matches_wrappable_command(&prog, &rest, &tokens[1..])
}

fn matches_wrappable_command(prog: &str, norm_rest: &[String], raw_rest: &[String]) -> bool {
    if matches!(
        prog,
        "tsc"
            | "tsgo"
            | "eslint"
            | "biome"
            | "vitest"
            | "jest"
            | "pytest"
            | "ruff"
            | "pyright"
            | "mypy"
            | "ktlint"
            | "detekt"
            | "gdlint"
            | "gradlew"
            | "phpstan"
            | "psalm"
            | "phpunit"
            | "pest"
            | "pint"
            | "vue-tsc"
            | "godot"
            | "godot4"
            | "sonar"
            | "sonar-scanner"
    ) {
        return true;
    }
    if matches!(prog, "npx" | "bunx")
        && let Some(wrapped) = raw_rest.iter().find(|t| !t.starts_with('-'))
    {
        return matches!(
            normalize_bin_name(wrapped).as_str(),
            "tsc" | "tsgo" | "eslint" | "biome" | "vitest" | "jest" | "vue-tsc" | "pyright"
        );
    }
    let two = (prog, norm_rest.first().map(String::as_str).unwrap_or(""));
    if matches!(
        two,
        ("cargo", "test" | "check" | "clippy" | "build")
            | ("npm" | "pnpm" | "yarn", "test" | "build" | "lint")
            | ("bun" | "composer", "test")
            | ("dart", "analyze" | "test")
            | ("flutter", "test" | "analyze")
            | ("node", "--test")
    ) {
        return true;
    }
    let raw_two = raw_rest.get(1).map(String::as_str).unwrap_or("");
    matches!(
        (prog, raw_rest.first().map(String::as_str).unwrap_or(""), raw_two),
        ("npm", "run", "build" | "lint" | "typecheck")
            | ("php", "artisan", "test")
            | ("python" | "python3" | "py", "-m", "pytest")
    )
}

fn normalize_bin_name(token: &str) -> String {
    let base = token.rsplit(['/', '\\']).next().unwrap_or(token);
    let lower = base.to_ascii_lowercase();
    lower
        .strip_suffix(".exe")
        .or_else(|| lower.strip_suffix(".cmd"))
        .or_else(|| lower.strip_suffix(".bat"))
        .unwrap_or(&lower)
        .to_owned()
}

pub fn strip_tool_namespace(tool_name: Option<&str>) -> Option<&str> {
    let name = tool_name.map(str::trim).filter(|s| !s.is_empty())?;
    let bare = name.rsplit("__").next().unwrap_or(name);
    Some(bare.rsplit(':').next().unwrap_or(bare))
}

/// Returns `true` when `tool_name` is safe while Circuit Breaker is OPEN: it reads, or it lets
/// the agent stop and involve a person (ask, mark the task blocked, record a lesson, report an
/// Anvil defect) instead of retrying.
pub fn is_read_only_tool(tool_name: Option<&str>) -> bool {
    let Some(bare) = strip_tool_namespace(tool_name) else {
        return false;
    };
    matches!(
        bare,
        "read_file"
            | "Read"
            | "view_file"
            | "view_file_outline"
            | "view_code_item"
            | "grep_search"
            | "find_by_name"
            | "list_dir"
            | "Grep"
            | "Glob"
            | "LS"
            | "list_resources"
            | "read_resource"
            | "mem_search"
            | "mem_timeline"
            | "mem_get"
            | "mem_context"
            | "task_list"
            | "task_get"
            | "task_resume"
            | "code_exec"
            | "context_pack"
            | "search"
            | "grep"
            | "ToolSearch"
            | "AskUserQuestion"
            | "TodoWrite"
            | "Skill"
            | "WebFetch"
            | "WebSearch"
            | "mem_save"
            | "task_update"
            | "review_log"
            | "issue_report"
    ) || bare.starts_with("graph_")
}

/// Returns `true` when `tool_name` mutates workspace files and warrants Tier 0 + graph + mem checks.
pub fn is_mutating_file_tool(tool_name: Option<&str>) -> bool {
    let Some(bare) = strip_tool_namespace(tool_name) else {
        return false;
    };
    matches!(
        bare,
        "edit_file"
            | "write_file"
            | "write_to_file"
            | "replace_file_content"
            | "multi_replace_file_content"
            | "Edit"
            | "Write"
            | "MultiEdit"
            | "NotebookEdit"
            | "apply_patch"
    )
}

/// Returns `true` when `cmd` safely invokes `anvil circuit status`.
pub fn is_circuit_status_command(cmd: &str) -> bool {
    circuit_subcommand(cmd).as_deref() == Some("status")
}

/// Returns `true` when `cmd` is one plain `git status|diff|log|show|blame` call: inspecting the
/// failure stays possible while Circuit Breaker is OPEN.
pub fn is_inspection_command(cmd: &str) -> bool {
    const CHAINING: [&str; 8] = [";", "&&", "||", "|", ">", "<", "`", "$("];
    if CHAINING.iter().any(|op| cmd.contains(op)) {
        return false;
    }
    let tokens = split_shell_tokens(cmd);
    let mut words = tokens.iter().map(String::as_str).filter(|t| *t != "--no-pager");
    words.next() == Some("git")
        && matches!(words.next(), Some("status" | "diff" | "log" | "show" | "blame"))
}

/// Returns `true` when `cmd` installs a tool for the whole machine (a global package, a system
/// package, a `cargo install`): the kind of fact the user's global memory keeps.
pub fn is_machine_install_command(cmd: &str) -> bool {
    let tokens = split_shell_tokens(cmd);
    let words: Vec<&str> = tokens.iter().map(String::as_str).collect();
    let has = |flag: &str| words.contains(&flag);
    let global = has("-g") || has("--global") || has("--user");
    match words.as_slice() {
        ["npm" | "pnpm" | "bun", "i" | "install" | "add", ..] => global,
        ["yarn", "global", "add", ..] => true,
        ["pip" | "pip3", "install", ..] => has("--user"),
        [
            "pipx" | "cargo" | "go" | "gem" | "brew" | "winget" | "choco" | "scoop",
            "install",
            ..,
        ]
        | ["uv" | "dotnet", "tool", "install", ..] => true,
        ["sudo", "apt" | "apt-get" | "dnf" | "yum" | "pacman", ..]
        | ["apt" | "apt-get" | "dnf" | "yum", "install", ..] => true,
        _ => false,
    }
}

/// Returns `true` when `cmd` safely invokes `anvil circuit reset`.
pub fn is_circuit_reset_command(cmd: &str) -> bool {
    circuit_subcommand(cmd).as_deref() == Some("reset")
}

/// Returns `true` when `cmd` is already wrapped with `anvil run`.
pub fn is_anvil_run_command(cmd: &str) -> bool {
    let tokens = split_shell_tokens(cmd);
    let Some(idx) = skip_anvil_global_flags(&tokens) else {
        return false;
    };
    tokens.get(idx).map(String::as_str) == Some("run")
}

/// Working-directory changes a shell call may make before `anvil circuit <sub>`.
const CD_COMMANDS: &[&str] = &["cd", "chdir", "pushd", "set-location", "sl", "push-location"];

/// The `<sub>` of a call that is one `anvil circuit <sub>`, after any directory changes, with no
/// output kept but discarded streams (`2>&1`, `> /dev/null`): the shells' usual ways to run it.
fn circuit_subcommand(cmd: &str) -> Option<String> {
    let script = crate::shell::lex::parse(cmd);
    if !script.nested.is_empty() {
        return None;
    }
    let mut found = None;
    for seg in &script.segments {
        let Some(program) = seg.args.first().map(|arg| normalize_bin_name(arg)) else {
            continue;
        };
        if found.is_none() && CD_COMMANDS.contains(&program.as_str()) {
            continue;
        }
        let kept_output = seg.outputs.iter().any(|out| !crate::roles::writes::is_discard(out));
        if found.is_some() || program != "anvil" || seg.piped_in || kept_output {
            return None;
        }
        let idx = skip_anvil_global_flags(&seg.args)?;
        if seg.args.get(idx).map(String::as_str) != Some("circuit") || seg.args.len() != idx + 2 {
            return None;
        }
        found = seg.args.get(idx + 1).cloned();
    }
    found
}

fn skip_anvil_global_flags(tokens: &[String]) -> Option<usize> {
    let first = tokens.first()?;
    if normalize_bin_name(first) != "anvil" {
        return None;
    }
    let mut idx = 1usize;
    while let Some(tok) = tokens.get(idx).map(String::as_str) {
        if matches!(tok, "--root" | "--repo") {
            idx += 2;
        } else if tok == "--no-color" || tok.starts_with("--root=") || tok.starts_with("--repo=") {
            idx += 1;
        } else {
            break;
        }
    }
    Some(idx)
}

fn split_shell_tokens(cmd: &str) -> Vec<String> {
    let (mut out, mut cur, mut quote) = (Vec::new(), String::new(), None::<char>);
    let mut chars = cmd.chars().peekable();
    while let Some(ch) = chars.next() {
        if let Some(q) = quote {
            if ch == '\\' && q == '"' && chars.peek().is_some_and(|n| matches!(*n, '"' | '\\')) {
                if let Some(next_ch) = chars.next() {
                    cur.push(next_ch);
                }
            } else if ch == q {
                quote = None;
            } else {
                cur.push(ch);
            }
        } else if matches!(ch, '"' | '\'') {
            quote = Some(ch);
        } else if ch.is_whitespace() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Extracts and normalizes a repository-relative target file path from `tool_input`.
pub fn extract_rel_file(root: &Path, tool_input: Option<&Value>) -> Option<String> {
    let raw = extract_raw_file_path(tool_input)?;
    let path = Path::new(raw);
    let rel = if path.is_absolute() {
        let root_canon = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
        let target_canon = canonicalize_with_existing_ancestor(path);
        relativize_path(&root_canon, &target_canon)
    } else {
        relativize_path(root, path)
    };
    let norm = CodeGraph::normalize_rel_path(&rel);
    (!norm.is_empty()).then_some(norm)
}

/// Returns `true` when `target` is inside `root` (handles non-existent new paths too).
pub fn is_within_root(root: &Path, target: &Path) -> bool {
    let root_canon = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let target_canon = canonicalize_with_existing_ancestor(target);
    let rel = relativize_path(&root_canon, &target_canon);
    let is_abs_or_parent = rel.starts_with('/')
        || rel.starts_with("../")
        || rel == ".."
        || (rel.len() >= 2 && rel.as_bytes()[1] == b':');
    !is_abs_or_parent
}

fn canonicalize_with_existing_ancestor(path: &Path) -> PathBuf {
    if let Ok(c) = path.canonicalize() {
        return c;
    }
    let mut missing = Vec::new();
    let mut cur = Some(path);
    while let Some(p) = cur {
        if p.exists() {
            let mut base = p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
            for seg in missing.into_iter().rev() {
                base.push(seg);
            }
            return base;
        }
        if let Some(name) = p.file_name() {
            missing.push(name.to_os_string());
        }
        cur = p.parent();
    }
    path.to_path_buf()
}

#[cfg(test)]
mod circuit_tests {
    use super::*;

    #[test]
    fn an_open_circuit_still_lets_the_agent_inspect_ask_and_escalate() {
        for tool in [
            "mcp__anvil__search",
            "mcp__anvil__grep",
            "ToolSearch",
            "AskUserQuestion",
            "mcp__anvil__task_update",
            "mcp__anvil__mem_save",
            "mcp__anvil__issue_report",
        ] {
            assert!(is_read_only_tool(Some(tool)), "{tool}");
        }
        for tool in ["Edit", "Write", "Bash", "mcp__anvil__task_done", "Agent"] {
            assert!(!is_read_only_tool(Some(tool)), "{tool}");
        }
    }

    #[test]
    fn machine_wide_installs_are_told_apart_from_project_installs() {
        assert!(is_machine_install_command("npm install -g typescript"));
        assert!(is_machine_install_command("cargo install ripgrep"));
        assert!(is_machine_install_command("winget install GitHub.cli"));
        assert!(is_machine_install_command("pip install --user black"));
        assert!(is_machine_install_command("uv tool install ruff"));
        assert!(!is_machine_install_command("npm install"));
        assert!(!is_machine_install_command("npm install lodash"));
        assert!(!is_machine_install_command("pip install -r requirements.txt"));
        assert!(!is_machine_install_command("cargo build"));
    }

    #[test]
    fn only_plain_git_inspection_commands_count_as_inspection() {
        assert!(is_inspection_command("git diff"));
        assert!(is_inspection_command("git --no-pager log -5 --oneline"));
        assert!(is_inspection_command("git status --short"));
        assert!(!is_inspection_command("git commit -m x"));
        assert!(!is_inspection_command("git diff && rm -rf src"));
        assert!(!is_inspection_command("git diff > out.txt"));
        assert!(!is_inspection_command("cargo test"));
    }

    #[test]
    fn circuit_reset_and_status_are_recognized_after_a_cd_or_with_discarded_streams() {
        for reset in [
            "anvil circuit reset",
            "cd \"/c/Dev/my repo\" && anvil circuit reset",
            "Set-Location C:\\repo; anvil --root . circuit reset 2>&1",
            "anvil circuit reset > /dev/null",
            "C:\\tools\\anvil.exe circuit reset",
        ] {
            assert!(is_circuit_reset_command(reset), "{reset}");
        }
        assert!(is_circuit_status_command("cd repo && anvil circuit status 2>&1"));
        for other in [
            "anvil circuit reset && rm -rf src",
            "anvil circuit reset; cargo build",
            "anvil circuit reset | tee out.txt",
            "anvil circuit reset > out.txt",
            "echo $(anvil circuit reset)",
            "anvil circuit reset now",
            "cd repo && cargo build",
        ] {
            assert!(!is_circuit_reset_command(other), "{other}");
        }
    }
}

#[cfg(test)]
mod session_tests {
    use super::*;

    /// `centinela/` holds `trabajo/` and `iac/`, each initialized; the shell was left in a subfolder.
    #[test]
    fn the_session_is_the_folder_the_host_opened_not_where_the_shell_went() {
        let dir = tempfile::tempdir().unwrap();
        let umbrella = dir.path().join("centinela");
        for sub in [".harness", "trabajo/.harness", "trabajo/backend", "iac/.harness"] {
            std::fs::create_dir_all(umbrella.join(sub)).unwrap();
        }
        let shell = umbrella.join("trabajo/backend");
        let cwd = shell.to_string_lossy();
        let root = Path::new("/elsewhere");
        assert_eq!(session_root_from(root, Some(&cwd), Some(&umbrella)), umbrella);
        assert_eq!(
            session_root_from(root, Some(&cwd), None),
            umbrella.join("trabajo"),
            "without the host's folder the shell's repository is all there is"
        );
        let gone = dir.path().join("deleted");
        assert_eq!(session_root_from(root, Some(&cwd), Some(&gone)), umbrella.join("trabajo"));
    }
}
