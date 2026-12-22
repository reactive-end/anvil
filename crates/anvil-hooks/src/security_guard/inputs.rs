//! The text of a tool call the guard inspects: a shell command, or the fields of an MCP tool.

use anvil_adapters::contract::NormalizedHookInput;
use serde_json::Value;

use super::super::payload::extract_command_field;

const MCP_SHELL_FIELDS: &[&str] = &["cli_command", "command", "cmd", "script"];
const MCP_QUERY_FIELDS: &[&str] = &["sql", "query", "statement"];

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
