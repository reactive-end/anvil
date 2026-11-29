//! The models `agy models` offers, cached for a day in `~/.anvil/agy-models.json`.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anvil_core::config::orchestrator::{AGY_PREFIX, is_agy_model_id};
use anvil_core::fs_util::atomic_write;
use anvil_core::proc_util::run_command_with_timeout;
use anvil_core::user_config::anvil_dir;
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

/// Families left out: Claude models run in Claude Code itself, and GPT-OSS is not used.
const EXCLUDED_PREFIXES: &[&str] = &["claude-", "gpt-oss-"];
const CACHE_TTL: Duration = Duration::from_secs(24 * 60 * 60);
const LIST_TIMEOUT: Duration = Duration::from_secs(60);

/// One `agy` model: its id (passed to `agy --model`) and display name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgyModel {
    pub id: String,
    pub label: String,
}

impl AgyModel {
    /// The executor model value (`agy:<id>`) the orchestrator config stores.
    pub fn executor_value(&self) -> String {
        format!("{AGY_PREFIX}{}", self.id)
    }
}

#[derive(Serialize, Deserialize)]
struct Cache {
    fetched_at: u64,
    models: Vec<AgyModel>,
}

/// The usable `agy` models: from the cache when it is under a day old, else from `agy models`.
/// Empty when `agy` is not installed or cannot list them, so callers can just leave them out.
pub fn available_models() -> Vec<AgyModel> {
    load(false).unwrap_or_default()
}

/// `anvil agy models [--json] [--refresh]`.
pub fn print(json: bool, refresh: bool) -> Result<()> {
    let models = load(refresh)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&models)?);
        return Ok(());
    }
    if models.is_empty() {
        println!("agy offers no usable models (Claude and GPT-OSS models are left out)");
    }
    for model in &models {
        println!("{:<34} {}", model.executor_value(), model.label);
    }
    Ok(())
}

fn load(refresh: bool) -> Result<Vec<AgyModel>> {
    if !refresh && let Some(models) = read_cache() {
        return Ok(models);
    }
    let models = list_from_agy()?;
    write_cache(&models);
    Ok(models)
}

fn list_from_agy() -> Result<Vec<AgyModel>> {
    let mut command = Command::new("agy");
    command.arg("models");
    let Ok(output) = run_command_with_timeout(&mut command, LIST_TIMEOUT) else {
        bail!("`agy` is not installed or not on PATH (Antigravity CLI)");
    };
    if output.timed_out || output.status_code != 0 {
        bail!("`agy models` failed: {}", String::from_utf8_lossy(&output.stderr).trim());
    }
    Ok(parse_models(&String::from_utf8_lossy(&output.stdout)))
}

/// `<id>\t<label>` lines; anything else (such as the "Fetching" line) is skipped.
fn parse_models(stdout: &str) -> Vec<AgyModel> {
    stdout
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .map(|(id, label)| AgyModel { id: id.trim().to_owned(), label: label.trim().to_owned() })
        .filter(|m| is_agy_model_id(&m.id))
        .filter(|m| !EXCLUDED_PREFIXES.iter().any(|prefix| m.id.starts_with(prefix)))
        .collect()
}

fn cache_path() -> Option<PathBuf> {
    anvil_dir().map(|dir| dir.join("agy-models.json"))
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn read_cache() -> Option<Vec<AgyModel>> {
    let cache: Cache = serde_json::from_str(&fs::read_to_string(cache_path()?).ok()?).ok()?;
    (now_secs().saturating_sub(cache.fetched_at) < CACHE_TTL.as_secs()).then_some(cache.models)
}

fn write_cache(models: &[AgyModel]) {
    let Some(path) = cache_path() else { return };
    let cache = Cache { fetched_at: now_secs(), models: models.to_vec() };
    if let Ok(bytes) = serde_json::to_vec_pretty(&cache) {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = atomic_write(&path, &bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_and_gpt_oss_models_are_left_out() {
        let stdout = "Fetching available models...\n\
            gemini-4-neon-high\tGemini 4 Neon (High)\n\
            gemini-3.8-flash-low\tGemini 3.8 Flash (Low)\n\
            gemini-pro-orchestrator\tOrchestrator (Carbon)\n\
            claude-opus-5-5-high\tClaude Opus 5.5 (High)\n\
            claude-sonnet-5-5-low\tClaude Sonnet 5.5 (Low)\n\
            gpt-oss-120b-medium\tGPT-OSS 120B (Medium)\n\
            bad id\tBroken\n";
        let models = parse_models(stdout);
        let ids: Vec<&str> = models.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["gemini-4-neon-high", "gemini-3.8-flash-low", "gemini-pro-orchestrator"]);
        assert_eq!(models[0].label, "Gemini 4 Neon (High)");
        assert_eq!(models[0].executor_value(), "agy:gemini-4-neon-high");
    }
}
