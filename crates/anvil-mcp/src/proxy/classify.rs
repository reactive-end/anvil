//! Whether an upstream tool mutates anything, failing closed: only a tool whose name reads as a
//! query (`get_*`, `list_*`, `search_*`, ...) with no action word in it counts as read-only. A
//! server's `readOnlyHint` can only confirm that; it never clears a name that says it acts.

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
    "replace",
    "truncate",
    "terminate",
    "prune",
    "upsert",
    "import",
    "restore",
    "rollback",
    "flush",
    "shutdown",
    "reboot",
];

pub(super) const MUTATION_TOKENS: &[&str] = &[
    "add", "apply", "approve", "archive", "cancel", "clear", "close", "comment", "disable", "done",
    "enable", "invoke", "move", "post", "put", "rank", "rebase", "record", "reject", "rename",
    "restart", "revert", "run", "save", "set", "skip", "start", "stop", "trigger",
];

pub(super) const PURE_READ_VERBS: &[&str] = &[
    "analyze",
    "check",
    "compare",
    "count",
    "describe",
    "explain",
    "fetch",
    "find",
    "get",
    "info",
    "inspect",
    "list",
    "lookup",
    "query",
    "read",
    "resolve",
    "retrieve",
    "search",
    "show",
    "summarize",
    "validate",
    "view",
    "whoami",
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

/// Whether `tool` changes anything, and so needs `allow_mutations = true`.
///
/// `readOnlyHint: false` or `destructiveHint: true` make any tool a mutation. Otherwise the name
/// decides ([`is_mutating_tool_name`]), except that an upstream server's `readOnlyHint: true` may
/// vouch for a name that is merely unknown (`browser_snapshot`), never for one that names an action.
pub fn is_mutating_tool(tool: &str, hints: ToolHints) -> bool {
    if hints.read_only == Some(false) || hints.destructive == Some(true) {
        return true;
    }
    if !is_mutating_tool_name(tool) {
        return false;
    }
    hints.read_only != Some(true) || names_an_action(tool)
}

/// Returns `true` unless the name reads as a pure query. Unknown names (`shell`, `call_aws`,
/// `browser_click`, `terminate_instances`) count as mutating: the proxy fails closed.
pub fn is_mutating_tool_name(tool: &str) -> bool {
    if names_an_action(tool) {
        return true;
    }
    let bare = tool.rsplit(['.', ':']).next().unwrap_or(tool);
    let bare_tokens = tokenize_tool_name(bare);
    // Namespaces come first (`graph_query`, `jira_get_issue`): the first verb-like word decides.
    let is_verb = |t: &str| {
        PURE_READ_VERBS.contains(&t)
            || NOUN_READ_PREFIXES.contains(&t)
            || MUTATION_TOKENS.contains(&t)
    };
    let Some(verb) = bare_tokens.iter().map(String::as_str).find(|t| is_verb(t)) else {
        return true;
    };
    if PURE_READ_VERBS.contains(&verb) {
        return bare_tokens
            .last()
            .is_some_and(|t| UNAMBIGUOUS_TAIL_MUTATIONS.contains(&t.as_str()));
    }
    if NOUN_READ_PREFIXES.contains(&verb) {
        return tokenize_tool_name(tool).iter().any(|t| MUTATION_TOKENS.contains(&t.as_str()));
    }
    true
}

/// `true` when a word of the name always means an action (`delete`, `exec`, `replace`, ...).
fn names_an_action(tool: &str) -> bool {
    tokenize_tool_name(tool).iter().any(|t| STRICT_MUTATING_TOKENS.contains(&t.as_str()))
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
