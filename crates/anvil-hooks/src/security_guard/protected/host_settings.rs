//! Edits of Claude Code's settings: fine, unless they take Anvil's hooks away.

use std::path::Path;

use anvil_core::fs_util::read_source;
use serde_json::Value;

/// How the settings run Anvil's hooks.
const HOOK_COMMAND: &str = "anvil hook";
/// Claude Code settings that turn every hook off.
const KILL_SWITCHES: &[&str] = &["disableAllHooks", "allowManagedHooksOnly"];
const MAX_SETTINGS_BYTES: u64 = 1024 * 1024;

/// `true` when the edit `tool_input` describes leaves fewer Anvil hooks in `rel`, or a switch that
/// disables hooks. An edit nobody can read is taken as one.
pub fn weakens_hooks(root: &Path, rel: &str, tool_input: Option<&Value>) -> bool {
    let Some(input) = tool_input else {
        return true;
    };
    let text = |value: &Value, keys: &[&str]| {
        keys.iter().find_map(|key| value.get(*key)?.as_str().map(str::to_owned))
    };
    if let Some(content) = text(input, &["content", "CodeContent", "contents"]) {
        let current = read_source(&root.join(rel), MAX_SETTINGS_BYTES).unwrap_or_default();
        return weakens(&current, &content);
    }
    let edits: Vec<&Value> = match input.get("edits").and_then(Value::as_array) {
        Some(edits) => edits.iter().collect(),
        None => vec![input],
    };
    edits.into_iter().any(|edit| {
        let old = text(edit, &["old_string", "oldText", "TargetContent"]);
        let new = text(edit, &["new_string", "newText", "ReplacementContent"]);
        match (old, new) {
            (Some(old), Some(new)) => weakens(&old, &new),
            _ => true,
        }
    })
}

fn weakens(before: &str, after: &str) -> bool {
    let hooks = |text: &str| text.matches(HOOK_COMMAND).count();
    let blocking = |text: &str| text.matches("\"onFailure\"").count();
    let disables = KILL_SWITCHES.iter().any(|s| after.contains(s) && !before.contains(s));
    disables || hooks(after) < hooks(before) || blocking(after) < blocking(before)
}
