//! Secret files reached through a tool's own path fields rather than a shell command.

use std::path::Path;

use anvil_adapters::contract::NormalizedHookInput;
use anvil_core::config::security_guard::GuardCategory;
use serde_json::Value;

use super::super::payload::{extract_rel_file, is_mutating_file_tool, strip_tool_namespace};
use super::super::shell::{Risk, expand, secrets};
use super::Found;
use super::inputs::{collect_strings, is_mcp_tool};

const RISK: Risk = Risk::new(GuardCategory::Secrets, "accessing a secret/credential file");
/// Parts of an MCP tool's field name that say it holds a file.
const FILE_FIELDS: &[&str] = &["path", "file", "uri", "source", "document"];
const MAX_DEPTH: usize = 4;

/// The secret file a file tool, a search, or an MCP tool names, or `None`.
pub fn describe(root: &Path, input: &NormalizedHookInput) -> Option<Found> {
    let tool = input.tool_name.as_deref();
    let named = if tool.is_some_and(|name| name.starts_with("mcp__anvil__")) {
        named_anywhere(input.tool_input.as_ref()?)
    } else if is_mcp_tool(tool) {
        named_in_fields(input.tool_input.as_ref()?, 0)
    } else if is_file_read_tool(tool) || is_mutating_file_tool(tool) {
        extract_rel_file(root, input.tool_input.as_ref())
            .filter(|rel| secrets::is_secret_file(rel))
            .or_else(|| named_by_glob(input.tool_input.as_ref()?))
    } else {
        None
    };
    named.map(|subject| Found { risk: RISK, subject })
}

pub fn is_file_read_tool(tool_name: Option<&str>) -> bool {
    strip_tool_namespace(tool_name).is_some_and(|bare| {
        matches!(bare, "read_file" | "Read" | "view_file" | "Grep" | "grep_search")
    })
}

/// `Grep` prints the lines of the files its `glob` picks.
fn named_by_glob(tool_input: &Value) -> Option<String> {
    let glob = ["glob", "Includes", "include"].iter().find_map(|key| tool_input.get(*key))?;
    let patterns: Vec<&str> = match glob {
        Value::Array(items) => items.iter().filter_map(Value::as_str).collect(),
        other => other.as_str()?.split([',', ' ', '{', '}']).collect(),
    };
    let secret = patterns.into_iter().filter(|p| !p.starts_with('!'));
    secret.into_iter().find(|p| secrets::is_secret_file(p)).map(str::to_owned)
}

/// Anvil's own MCP tools read files too (`grep` with explicit `paths`, `code_exec` scripts that call
/// it), so a secret file named anywhere in their input is treated like a `Read` of it.
fn named_anywhere(tool_input: &Value) -> Option<String> {
    let mut strings = Vec::new();
    collect_strings(tool_input, 0, &mut strings);
    strings.iter().find_map(|text| {
        std::iter::once((*text).to_owned())
            .chain(expand::string_literals(text))
            .find(|candidate| secrets::is_secret_file(candidate))
    })
}

/// A path-like field of any MCP tool (`path`, `file_path`, `uri`), at any level of its input.
fn named_in_fields(value: &Value, depth: usize) -> Option<String> {
    if depth > MAX_DEPTH {
        return None;
    }
    match value {
        Value::Array(items) => items.iter().find_map(|item| named_in_fields(item, depth + 1)),
        Value::Object(fields) => fields.iter().find_map(|(key, item)| {
            let lower = key.to_ascii_lowercase();
            let holds_file = FILE_FIELDS.iter().any(|part| lower.contains(part));
            let mut texts = Vec::new();
            if holds_file && !item.is_object() {
                collect_strings(item, depth + 1, &mut texts);
            }
            let secret = texts.into_iter().find(|t| is_secret_path(t)).map(str::to_owned);
            secret.or_else(|| named_in_fields(item, depth + 1))
        }),
        _ => None,
    }
}

fn is_secret_path(text: &str) -> bool {
    let path = text.strip_prefix("file://").unwrap_or(text);
    !path.contains(['\n', ' ']) && !path.contains("://") && secrets::is_secret_file(path)
}
