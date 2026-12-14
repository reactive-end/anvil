//! Text the guard inspects beyond a plain shell command, and its self-protection rules.
//!
//! The agent must not be able to relax its own guard, so changes to the guard configuration always
//! need the user, whatever the configured decisions say.

use std::path::Path;

use anvil_adapters::contract::NormalizedHookInput;
use serde_json::Value;

use super::super::payload::{extract_command_field, extract_rel_file, is_mutating_file_tool};
use super::super::shell::command_name;
use super::super::shell::expand::{self, Invocation};

const MCP_SHELL_FIELDS: &[&str] = &["cli_command", "command", "cmd", "script"];
const MCP_QUERY_FIELDS: &[&str] = &["sql", "query", "statement"];
const GUARD_WRITERS: &[&str] = &["set", "add", "remove", "reset"];
/// Files that decide what the guard allows: the repository config, the MCP proxy policy, and the
/// safe-mode switch.
const PROTECTED_FILES: &[&str] =
    &[".harness/config.json", ".harness/mcp-proxy.json", anvil_core::safe_mode::STATE_FILE];
/// Programs that only read the files named in their arguments.
const READERS: &[&str] = &[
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
    "grep",
    "rg",
    "egrep",
    "fgrep",
    "findstr",
    "select-string",
    "sls",
    "diff",
    "cmp",
    "file",
    "stat",
    "ls",
    "dir",
    "get-item",
    "test-path",
    "test",
    "[",
    "[[",
    "code",
    "echo",
    "printf",
    "write-output",
    "write-host",
];
/// `git` subcommands that leave the working tree alone.
const GIT_READERS: &[&str] = &["diff", "show", "log", "status", "blame", "ls-files", "add", "grep"];

/// How a piece of tool input is interpreted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextKind {
    /// A shell command line.
    Shell,
    /// SQL, MongoDB, or Redis text sent to a database tool.
    Query,
}

/// A string from the tool input that the guard inspects.
#[derive(Debug, Clone, Copy)]
pub struct GuardText<'a> {
    pub kind: TextKind,
    pub text: &'a str,
}

/// Returns `true` for MCP tools other than Anvil's own server.
pub fn is_mcp_tool(tool_name: Option<&str>) -> bool {
    tool_name.is_some_and(|name| name.starts_with("mcp__") && !name.starts_with("mcp__anvil__"))
}

/// Collects the command text of `input`: the shell command field, and for MCP tools every
/// shell-like and SQL-like top-level string field.
pub fn guard_texts(input: &NormalizedHookInput) -> Vec<GuardText<'_>> {
    if !is_mcp_tool(input.tool_name.as_deref()) {
        return extract_command_field(input.tool_input.as_ref())
            .map(|(_, text)| GuardText { kind: TextKind::Shell, text })
            .into_iter()
            .collect();
    }
    let Some(fields) = input.tool_input.as_ref().and_then(Value::as_object) else {
        return Vec::new();
    };
    let pick = |names: &'static [&'static str], kind: TextKind| {
        names.iter().filter_map(move |name| {
            let text = fields.get(*name)?.as_str()?.trim();
            (!text.is_empty()).then_some(GuardText { kind, text })
        })
    };
    pick(MCP_SHELL_FIELDS, TextKind::Shell).chain(pick(MCP_QUERY_FIELDS, TextKind::Query)).collect()
}

/// Explains why the call touches the guard's own configuration, or `None` when it does not.
pub fn protects_config(
    root: &Path,
    input: &NormalizedHookInput,
    texts: &[GuardText<'_>],
) -> Option<&'static str> {
    let shell: Vec<&GuardText<'_>> = texts.iter().filter(|t| t.kind == TextKind::Shell).collect();
    if shell.iter().any(|t| runs_docs_verify(t.text)) {
        return Some("recording a human review of the documentation");
    }
    if shell.iter().any(|t| runs_safe_mode_off(t.text)) {
        return Some("turning safe mode off, which lets Anvil work without asking");
    }
    let shell_hit = shell.iter().any(|t| runs_guard_writer(t.text) || shell_edits_config(t.text));
    (shell_hit || file_edits_config(root, input)).then_some("changing the security guard settings")
}

/// Returns `true` when `cmd` runs `anvil docs verify`: a human review only the user may record.
fn runs_docs_verify(cmd: &str) -> bool {
    let expansion = expand::expand(cmd);
    expansion.invocations.iter().any(is_docs_verify)
        || expansion.inline_code.iter().any(|code| names_docs_verify(code))
}

fn is_docs_verify(inv: &Invocation) -> bool {
    matches!(inv.name.as_str(), "anvil" | "cargo")
        && inv.args.windows(2).any(|w| w[0] == "docs" && w[1] == "verify")
}

fn names_docs_verify(code: &str) -> bool {
    mentions(code, "anvil docs verify")
}

/// Returns `true` when `cmd` runs `anvil safe-mode off`: only the user may stop the guard asking.
fn runs_safe_mode_off(cmd: &str) -> bool {
    let expansion = expand::expand(cmd);
    expansion.invocations.iter().any(is_safe_mode_off)
        || expansion.inline_code.iter().any(|code| mentions(code, "anvil safe-mode off"))
}

fn is_safe_mode_off(inv: &Invocation) -> bool {
    matches!(inv.name.as_str(), "anvil" | "cargo")
        && inv.args.windows(2).any(|w| w[0] == "safe-mode" && w[1] == "off")
}

/// `code`, its whitespace collapsed and lowercased, contains `phrase`.
fn mentions(code: &str, phrase: &str) -> bool {
    code.split_whitespace().collect::<Vec<_>>().join(" ").to_ascii_lowercase().contains(phrase)
}

/// Returns `true` when `cmd` runs `anvil guard set|add|remove|reset` in a form the expander sees.
fn runs_guard_writer(cmd: &str) -> bool {
    let expansion = expand::expand(cmd);
    expansion.invocations.iter().any(is_guard_writer)
        || expansion.inline_code.iter().any(|code| names_guard_writer(code))
}

fn is_guard_writer(inv: &Invocation) -> bool {
    matches!(inv.name.as_str(), "anvil" | "cargo")
        && inv.args.windows(2).any(|w| w[0] == "guard" && GUARD_WRITERS.contains(&w[1].as_str()))
}

fn names_guard_writer(code: &str) -> bool {
    GUARD_WRITERS.iter().any(|verb| mentions(code, &format!("anvil guard {verb}")))
}

/// `true` when a shell command may write a protected file: it redirects into one, or a program
/// other than a plain reader names one. Matching is by path, never by the text being written, so
/// `sed -i`, `cp` and `echo >` are caught whatever they change.
fn shell_edits_config(cmd: &str) -> bool {
    let unified = cmd.replace('\\', "/");
    let names_protected = PROTECTED_FILES.iter().any(|path| unified.contains(path));
    if !names_protected && !unified.contains(".harness") {
        return false;
    }
    expand::expand(cmd).invocations.iter().any(|inv| {
        let writes = inv.outputs.iter().any(|out| is_protected_file(out, names_protected));
        let names = inv.args.iter().chain(&inv.inputs).any(|arg| is_protected_file(arg, true));
        writes || (names && !is_reader(inv))
    })
}

/// `true` for a path that is (or, after a `cd .harness`, may be) a protected file.
fn is_protected_file(path: &str, exact: bool) -> bool {
    let unified = path.trim().replace('\\', "/");
    PROTECTED_FILES.iter().any(|protected| {
        let name = protected.rsplit('/').next().unwrap_or(protected);
        unified == *protected
            || unified.ends_with(&format!("/{protected}"))
            || (!exact && (unified == name || unified.ends_with(&format!("/{name}"))))
    })
}

fn is_reader(inv: &Invocation) -> bool {
    let name = command_name(&inv.name);
    if name == "git" {
        return inv.args.first().is_some_and(|sub| GIT_READERS.contains(&sub.as_str()));
    }
    READERS.contains(&name.as_str()) && inv.outputs.is_empty()
}

/// Any direct edit of a protected file needs the user, whatever it changes.
fn file_edits_config(root: &Path, input: &NormalizedHookInput) -> bool {
    if !is_mutating_file_tool(input.tool_name.as_deref()) {
        return false;
    }
    extract_rel_file(root, input.tool_input.as_ref())
        .is_some_and(|rel| is_protected_file(&rel, true))
}

/// Every string in a tool input, a few levels deep.
pub fn collect_strings<'a>(value: &'a Value, depth: usize, out: &mut Vec<&'a str>) {
    if depth > 4 {
        return;
    }
    match value {
        Value::String(s) => out.push(s),
        Value::Array(items) => items.iter().for_each(|v| collect_strings(v, depth + 1, out)),
        Value::Object(map) => map.values().for_each(|v| collect_strings(v, depth + 1, out)),
        _ => {}
    }
}
