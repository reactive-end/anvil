//! How much context Anvil puts in front of the model, measured on a fresh repository so it
//! reflects this release and not the project's data: session start, after a compaction, the first
//! and a later prompt, the MCP tool list and the managed CLAUDE.md block. Compared with a
//! committed baseline, a release that grows any of them by more than the tolerance fails.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::cases::hook_output;
use anvil_core::fs_util::atomic_write;

/// Growth allowed over the baseline before a metric counts as a regression.
const TOLERANCE: f64 = 0.10;
/// Absolute slack in bytes, so tiny metrics do not fail on a few characters.
const SLACK_BYTES: u64 = 256;

/// Bytes per metric.
pub type Metrics = BTreeMap<String, u64>;

#[derive(Debug, Default, Serialize, Deserialize)]
struct Baseline {
    anvil_version: String,
    metrics: Metrics,
}

/// One metric against its baseline.
#[derive(Debug, Clone, Serialize)]
pub struct Comparison {
    pub metric: String,
    pub bytes: u64,
    pub baseline: Option<u64>,
    pub regressed: bool,
}

/// Measures every metric on the fresh repository at `root` with the global home `home`.
pub fn measure(root: &Path, home: &Path) -> Result<Metrics> {
    let hook = |event: &str, payload: serde_json::Value| -> Result<u64> {
        let mut payload = payload;
        payload["session_id"] = json!("anvil-eval-footprint");
        payload["cwd"] = json!(root.to_string_lossy());
        Ok(hook_output(root, Some(home), event, &payload.to_string())?.len() as u64)
    };
    let mut metrics = Metrics::new();
    metrics.insert(
        "session_start".to_owned(),
        hook("SessionStart", json!({ "hook_event_name": "SessionStart", "source": "startup" }))?,
    );
    metrics.insert(
        "session_compact".to_owned(),
        hook("SessionStart", json!({ "hook_event_name": "SessionStart", "source": "compact" }))?,
    );
    let prompt = json!({ "hook_event_name": "UserPromptSubmit", "prompt": "fix the login bug" });
    metrics.insert("prompt_first".to_owned(), hook("user-prompt-submit", prompt.clone())?);
    metrics.insert("prompt_later".to_owned(), hook("user-prompt-submit", prompt)?);
    let tools = serde_json::to_string(&anvil_mcp::router::tool_definitions())?;
    metrics.insert("mcp_tools".to_owned(), tools.len() as u64);
    let claude_md = std::fs::read_to_string(root.join("CLAUDE.md")).unwrap_or_default();
    metrics.insert("claude_md".to_owned(), claude_md.len() as u64);
    Ok(metrics)
}

fn baseline_path(root: &Path) -> std::path::PathBuf {
    root.join(".harness").join("evals").join("baseline.json")
}

/// Compares `metrics` with the baseline kept in `root`, if any.
pub fn compare(root: &Path, metrics: &Metrics) -> Vec<Comparison> {
    let baseline: Baseline = std::fs::read_to_string(baseline_path(root))
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    metrics
        .iter()
        .map(|(metric, &bytes)| {
            let base = baseline.metrics.get(metric).copied();
            let regressed =
                base.is_some_and(|b| bytes > ((b as f64) * (1.0 + TOLERANCE)) as u64 + SLACK_BYTES);
            Comparison { metric: metric.clone(), bytes, baseline: base, regressed }
        })
        .collect()
}

/// Writes `metrics` as the new baseline.
pub fn save_baseline(root: &Path, metrics: &Metrics) -> Result<()> {
    let path = baseline_path(root);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .with_context(|| format!("failed to create {}", dir.display()))?;
    }
    let baseline =
        Baseline { anvil_version: env!("CARGO_PKG_VERSION").to_owned(), metrics: metrics.clone() };
    atomic_write(&path, format!("{}\n", serde_json::to_string_pretty(&baseline)?).as_bytes())
}
