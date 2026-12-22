//! `issue_report`: an agent reports a defect of Anvil itself; it is sanitized and queued in the
//! user's `~/.anvil/issues`. The user files it (`anvil issue send`); in `auto` mode the end of the
//! turn does.

use anvil_core::config::AnvilConfig;
use anvil_core::issue_report::{self, IssueDraft, QueueOutcome};
use anyhow::Result;
use serde_json::{Value, json};

use crate::McpServer;
use crate::tools_memory::{optional_str, required_str, string_array_arg};

pub(crate) fn handle_issue_report(server: &McpServer, args: &Value) -> Result<Value> {
    let draft = IssueDraft {
        kind: Some(optional_str(args, "kind").unwrap_or("bug").parse()?),
        component: required_str(args, "component")?.to_owned(),
        title: required_str(args, "title")?.to_owned(),
        what_happened: required_str(args, "what_happened")?.to_owned(),
        expected: optional_str(args, "expected").unwrap_or_default().to_owned(),
        steps: string_array_arg(args, "steps"),
        evidence: optional_str(args, "evidence").map(str::to_owned),
    };
    let root = server.repo_root();
    let stacks = AnvilConfig::load_or_default(root)
        .map(|cfg| {
            cfg.stacks
                .iter()
                .filter_map(|s| serde_json::to_value(s).ok()?.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let outcome =
        issue_report::report(&draft, Some(root), stacks, anvil_memory::redactor::redact_text)?;
    let (status, fingerprint) = match &outcome {
        None => ("off", None),
        Some(QueueOutcome::Queued(i)) => ("queued", Some(i.fingerprint.clone())),
        Some(QueueOutcome::AlreadyPending(i)) => ("already_queued", Some(i.fingerprint.clone())),
        Some(QueueOutcome::AlreadyFiled(i)) => ("already_filed", Some(i.fingerprint.clone())),
    };
    Ok(json!({
        "status": status,
        "report_id": fingerprint,
        "message": issue_report::outcome_message(outcome.as_ref()),
    }))
}
