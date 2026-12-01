//! Claude Code hook JSON translator and config mergers.

pub mod agents;
pub mod config;
pub mod mcp_servers;
pub mod permissions;
pub mod plugin;

use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::contract::{AdapterKind, HookEvent, HookOutcome, NormalizedHookInput, PermissionAction};
use crate::inbox;

#[derive(Debug, Default, Deserialize)]
struct RawClaudeInput {
    #[serde(alias = "hookEventName")]
    hook_event_name: Option<String>,
    cwd: Option<String>,
    #[serde(alias = "sessionId")]
    session_id: Option<String>,
    #[serde(alias = "agentId")]
    agent_id: Option<String>,
    #[serde(alias = "agentType")]
    agent_type: Option<String>,
    #[serde(alias = "transcriptPath")]
    transcript_path: Option<String>,
    #[serde(alias = "toolUseId")]
    tool_use_id: Option<String>,
    #[serde(alias = "toolName")]
    tool_name: Option<String>,
    #[serde(alias = "toolInput")]
    tool_input: Option<Value>,
    #[serde(alias = "tool_output", alias = "toolOutput", alias = "toolResponse")]
    tool_response: Option<Value>,
    prompt: Option<String>,
    #[serde(alias = "userPrompt")]
    user_prompt: Option<String>,
    /// Why the tool call failed (`PostToolUseFailure`).
    error: Option<Value>,
}

/// Parses Claude Code hook stdin JSON into a normalized hook input.
pub fn parse_input(raw_json: &str, event_hint: Option<HookEvent>) -> Result<NormalizedHookInput> {
    let raw: RawClaudeInput = if raw_json.trim().is_empty() {
        RawClaudeInput::default()
    } else {
        serde_json::from_str(raw_json).context("failed to parse Claude Code hook stdin JSON")?
    };

    let event = match (&raw.hook_event_name, event_hint) {
        (Some(name), _) => HookEvent::parse(name)?,
        (None, Some(hint)) => hint,
        (None, None) => anyhow::bail!("missing hook_event_name in Claude Code hook input"),
    };

    let user_prompt = raw
        .user_prompt
        .filter(|s| !s.trim().is_empty())
        .or_else(|| raw.prompt.clone().filter(|s| !s.trim().is_empty()));

    let tool_output = tool_outcome(event, raw.tool_name.as_deref(), raw.tool_response, raw.error);
    Ok(NormalizedHookInput {
        adapter: AdapterKind::ClaudeCode,
        event,
        cwd: raw.cwd,
        session_id: raw.session_id,
        agent_id: raw.agent_id,
        agent_type: raw.agent_type,
        transcript_path: raw.transcript_path,
        tool_use_id: raw.tool_use_id,
        tool_name: raw.tool_name,
        tool_input: raw.tool_input,
        tool_output,
        prompt: raw.prompt,
        user_prompt,
    })
}

/// The tool output with the exit code Claude Code leaves out: its shell tools report no exit code,
/// `PostToolUse` fires only after a call that succeeded, and `PostToolUseFailure` after one that
/// failed. An interrupted command gets no code: it neither passed nor failed.
fn tool_outcome(
    event: HookEvent,
    tool: Option<&str>,
    response: Option<Value>,
    error: Option<Value>,
) -> Option<Value> {
    let code = match event {
        HookEvent::PostToolUseFailure => 1,
        HookEvent::PostToolUse if matches!(tool, Some("Bash" | "PowerShell")) => 0,
        _ => return response,
    };
    let mut out = match response {
        Some(Value::Object(map)) => map,
        Some(Value::Null) | None => serde_json::Map::new(),
        Some(other) => serde_json::Map::from_iter([("output".to_owned(), other)]),
    };
    let interrupted = out.get("interrupted").and_then(Value::as_bool) == Some(true);
    let has_code = out.contains_key("exitCode") || out.contains_key("exit_code");
    if !has_code && !interrupted {
        out.insert("exitCode".to_owned(), Value::from(code));
    }
    if let Some(error) = error {
        out.entry("error").or_insert(error);
    }
    Some(Value::Object(out))
}

/// Renders a normalized `HookOutcome` into Claude Code's stdout JSON contract.
///
/// For `PostToolUse`, returns `additionalContext` directly and clears `.harness/.state/inbox.json`.
pub fn render_output(repo_root: &Path, event: HookEvent, outcome: &HookOutcome) -> Result<Value> {
    match event {
        HookEvent::PreToolUse => Ok(render_pre_tool_use(outcome)),
        HookEvent::PostToolUse | HookEvent::PostToolUseFailure => {
            let mut combined = inbox::drain_inbox(repo_root)?;
            combined.extend(outcome.messages.iter().cloned());
            Ok(render_additional_context(event.as_pascal_case(), &combined))
        }
        HookEvent::SessionStart => Ok(render_additional_context("SessionStart", &outcome.messages)),
        HookEvent::UserPromptSubmit => {
            // What the last turn left for the agent (a docs refresh it owes) comes first.
            let mut combined = inbox::drain_inbox(repo_root)?;
            combined.extend(outcome.messages.iter().cloned());
            Ok(render_additional_context("UserPromptSubmit", &combined))
        }
        HookEvent::PreInvocation => Ok(json!({})),
        HookEvent::Stop => Ok(render_stop(outcome)),
    }
}

/// Renders `PreToolUse` without ever granting permission on the user's behalf.
///
/// In Claude Code `permissionDecision: "allow"` skips the permission prompt, so a tool call that
/// merely passed the guards stays silent and follows the user's normal permission flow. Rewritten
/// input is returned without a decision for the same reason.
fn render_pre_tool_use(outcome: &HookOutcome) -> Value {
    let mut specific = Map::new();
    let decision = match outcome.action {
        PermissionAction::Allow => return json!({}),
        PermissionAction::Overwrite => None,
        PermissionAction::Deny => Some("deny"),
        PermissionAction::Ask => Some("ask"),
    };
    specific.insert("hookEventName".to_owned(), Value::String("PreToolUse".to_owned()));
    if let Some(decision) = decision {
        specific.insert("permissionDecision".to_owned(), Value::String(decision.to_owned()));
        if let Some(reason) = &outcome.reason {
            specific.insert("permissionDecisionReason".to_owned(), Value::String(reason.clone()));
        }
    } else {
        let Some(updated) = &outcome.updated_input else {
            return json!({});
        };
        specific.insert("updatedInput".to_owned(), updated.clone());
    }
    json!({ "hookSpecificOutput": Value::Object(specific) })
}

fn render_additional_context(
    event_name: &str,
    messages: &[crate::contract::InboxMessage],
) -> Value {
    let Some(text) = inbox::format_context(messages) else {
        return json!({});
    };
    json!({
        "hookSpecificOutput": {
            "hookEventName": event_name,
            "additionalContext": text
        }
    })
}

fn render_stop(outcome: &HookOutcome) -> Value {
    let mut obj = Map::new();
    if outcome.block_stop {
        obj.insert("decision".to_owned(), Value::String("block".to_owned()));
        if let Some(reason) =
            inbox::format_stop_reason(outcome.reason.as_deref(), &outcome.messages)
        {
            obj.insert("reason".to_owned(), Value::String(reason));
        }
    } else if let Some(msg) = inbox::format_for_user(&outcome.messages) {
        obj.insert("systemMessage".to_owned(), Value::String(msg));
    }
    Value::Object(obj)
}
