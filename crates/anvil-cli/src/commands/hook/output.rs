//! `PostToolUse`: long shell output reaches the model shortened (head, error lines, tail) with
//! the full text in `.harness/.state/logs/`, so a noisy command does not flood the context. The
//! tool already ran; only what the model sees changes.

use anvil_core::compressor::shorten::shorten_long_output;

use super::*;

/// The shortened Bash or PowerShell output to show the model, in the tool's own shape, or `None`
/// when the output fits, the feature is off, or the command already went through `anvil run`.
pub(super) fn shortened_shell_output(
    root: &Path,
    config: &AnvilConfig,
    input: &NormalizedHookInput,
) -> Option<Value> {
    if input.event != HookEvent::PostToolUse
        || !matches!(input.tool_name.as_deref(), Some("Bash" | "PowerShell"))
    {
        return None;
    }
    let command = extract_command_field(input.tool_input.as_ref()).map(|(_, cmd)| cmd)?;
    if command.trim_start().starts_with("anvil run") {
        return None;
    }
    let response = input.tool_output.as_ref()?.as_object()?;
    if response.get("isImage").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let max_lines = config.hooks.compress_output_lines;
    let max_chars = config.hooks.compress_output_chars();
    let mut updated = response.clone();
    // Fields the adapter added to read the outcome; the tool's own output has neither.
    updated.remove("exitCode");
    updated.remove("error");
    let mut changed = false;
    for stream in ["stdout", "stderr"] {
        let Some(text) = response.get(stream).and_then(Value::as_str) else {
            continue;
        };
        match shorten_long_output(root, text, max_lines, max_chars) {
            Ok(Some(short)) => {
                let _ = record_event(
                    root,
                    StatsEvent::CompressorSaved {
                        raw_bytes: text.len(),
                        compact_bytes: short.text.len(),
                    },
                );
                updated.insert(stream.to_owned(), Value::String(short.text));
                changed = true;
            }
            Ok(None) => {}
            Err(err) => error_log::log_hook_error(root, "post-tool-use:shorten-output", &err),
        }
    }
    changed.then_some(Value::Object(updated))
}
