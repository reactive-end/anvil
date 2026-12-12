//! MCP `check`: Anvil's tiered verification (`anvil check`) as a tool. With protocol 2026-07-28
//! and the tasks extension it runs in the background as a task; otherwise the call waits for it.

use std::path::Path;

use anvil_core::compressor::shorten::shorten_long_output;
use anyhow::{Result, bail};
use serde_json::{Value, json};

use crate::tasks::Job;

/// Lines of `anvil check` output returned whole; the rest goes to a log.
const MAX_OUTPUT_LINES: usize = 150;

/// The `anvil check` invocation for the tool's arguments.
pub fn check_job(args: &Value) -> Result<Job> {
    let mut cli = vec!["check".to_owned(), "--no-color".to_owned()];
    if let Some(tier) = args.get("tier").filter(|t| !t.is_null()) {
        let Some(tier) = tier.as_u64().filter(|t| *t <= 2) else {
            bail!("`tier` must be 0, 1 or 2");
        };
        cli.extend(["--tier".to_owned(), tier.to_string()]);
    }
    if let Some(scope) = args.get("scope").and_then(Value::as_str).filter(|s| !s.trim().is_empty())
    {
        cli.extend(["--scope".to_owned(), scope.trim().to_owned()]);
    }
    if args.get("no_tests").and_then(Value::as_bool) == Some(true) {
        cli.push("--no-tests".to_owned());
    }
    if args.get("staged").and_then(Value::as_bool) == Some(true) {
        cli.push("--staged".to_owned());
    }
    Ok(Job { args: cli, finish: check_result })
}

/// The `CallToolResult` of a finished `anvil check`: its output (shortened when long) and whether
/// it passed.
fn check_result(success: bool, output: &str, root: &Path) -> Value {
    let text = match shorten_long_output(root, output, MAX_OUTPUT_LINES, MAX_OUTPUT_LINES * 200) {
        Ok(Some(short)) => short.text,
        _ => output.to_owned(),
    };
    json!({
        "content": [{ "type": "text", "text": text }],
        "structuredContent": { "passed": success },
        "isError": !success,
    })
}
