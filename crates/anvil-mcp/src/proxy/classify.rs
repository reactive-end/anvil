//! Whether an upstream tool mutates anything: MCP annotations first, then the tool name.

use super::*;

pub(super) const STRICT_MUTATING_TOKENS: &[&str] = &[
    "append",
    "assign",
    "commit",
    "create",
    "delete",
    "deploy",
    "destroy",
    "drop",
    "edit",
    "eval",
    "exec",
    "execute",
    "grant",
    "insert",
    "install",
    "kill",
    "merge",
    "modify",
    "mutate",
    "patch",
    "publish",
    "purge",
    "push",
    "remove",
    "reset",
    "revoke",
    "send",
    "transition",
    "uninstall",
    "update",
    "upload",
    "wipe",
    "write",
];

pub(super) const MUTATION_TOKENS: &[&str] = &[
    "add", "apply", "approve", "archive", "cancel", "clear", "close", "comment", "disable", "done",
    "enable", "invoke", "move", "post", "put", "rank", "rebase", "record", "reject", "rename",
    "restart", "revert", "run", "save", "set", "skip", "start", "stop", "trigger",
];

pub(super) const PURE_READ_VERBS: &[&str] = &[
    "check", "count", "describe", "explain", "fetch", "find", "get", "inspect", "list", "query",
    "read", "search", "show", "view",
];

pub(super) const NOUN_READ_PREFIXES: &[&str] = &[
    "context", "diff", "health", "help", "impact", "log", "logs", "origin", "outline", "path",
    "ping", "stat", "stats", "status", "timeline", "version",
];

pub(super) const UNAMBIGUOUS_TAIL_MUTATIONS: &[&str] = &[
    "apply", "approve", "archive", "cancel", "clear", "disable", "enable", "invoke", "rebase",
    "reject", "rename", "restart", "revert", "save", "trigger",
];

/// The MCP tool annotations that say whether a tool changes anything. Absent when the upstream
/// server does not send them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ToolHints {
    pub read_only: Option<bool>,
    pub destructive: Option<bool>,
}

impl ToolHints {
    /// Reads `annotations.readOnlyHint` and `annotations.destructiveHint` from a `tools/list` entry.
    pub fn from_tool(tool: &Value) -> Self {
        let hint =
            |key: &str| tool.get("annotations").and_then(|a| a.get(key)).and_then(Value::as_bool);
        Self { read_only: hint("readOnlyHint"), destructive: hint("destructiveHint") }
    }
}

/// Whether `tool` changes anything, and so needs `allow_mutations = true`. The upstream server's
/// own annotations decide first: `readOnlyHint: true` is a read, `readOnlyHint: false` or
/// `destructiveHint: true` a mutation. Without them the name decides ([`is_mutating_tool_name`]).
pub fn is_mutating_tool(tool: &str, hints: ToolHints) -> bool {
    match (hints.read_only, hints.destructive) {
        (Some(read_only), _) => !read_only,
        (None, Some(true)) => true,
        (None, _) => is_mutating_tool_name(tool),
    }
}

/// Returns `true` when `tool` appears mutating/destructive and requires `allow_mutations = true`.
pub fn is_mutating_tool_name(tool: &str) -> bool {
    let bare = tool.rsplit(['.', ':']).next().unwrap_or(tool);
    let bare_tokens = tokenize_tool_name(bare);
    let all_tokens = tokenize_tool_name(tool);
    if all_tokens.iter().any(|t| STRICT_MUTATING_TOKENS.contains(&t.as_str())) {
        return true;
    }
    if let Some(lead) = bare_tokens.first().map(String::as_str) {
        if PURE_READ_VERBS.contains(&lead) {
            let tail_action = bare_tokens
                .last()
                .is_some_and(|t| UNAMBIGUOUS_TAIL_MUTATIONS.contains(&t.as_str()));
            return tail_action;
        }
        if NOUN_READ_PREFIXES.contains(&lead) {
            return all_tokens.iter().any(|t| MUTATION_TOKENS.contains(&t.as_str()));
        }
    }
    all_tokens.iter().any(|t| MUTATION_TOKENS.contains(&t.as_str()))
}

pub(super) fn tokenize_tool_name(tool: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    for segment in tool.split(['_', '-', '.', ':', '/']).filter(|s| !s.is_empty()) {
        let chars: Vec<char> = segment.chars().collect();
        let mut cur = String::new();
        for (i, &ch) in chars.iter().enumerate() {
            let prev_lower = i > 0 && chars[i - 1].is_ascii_lowercase();
            let next_lower = chars.get(i + 1).is_some_and(|c| c.is_ascii_lowercase());
            if !cur.is_empty() && ch.is_ascii_uppercase() && (prev_lower || next_lower) {
                tokens.push(cur.to_ascii_lowercase());
                cur.clear();
            }
            cur.push(ch);
        }
        if !cur.is_empty() {
            tokens.push(cur.to_ascii_lowercase());
        }
    }
    tokens
}
