//! The models `agy models` offers, cached for a day in `~/.anvil/agy-models.json`.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anvil_core::config::orchestrator::{AGY_PREFIX, EffortLevel, is_agy_model_id};
use anvil_core::fs_util::atomic_write;
use anvil_core::proc_util::run_command_with_timeout;
use anvil_core::user_config::anvil_dir;
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

/// Families left out: Claude models run in Claude Code itself, GPT-OSS is not used, and
/// `gemini-pro-orchestrator` is agy's own orchestrator model, not useful as an executor.
const EXCLUDED_PREFIXES: &[&str] = &["claude-", "gpt-oss-", "gemini-pro-orchestrator"];
const CACHE_TTL: Duration = Duration::from_secs(24 * 60 * 60);
const LIST_TIMEOUT: Duration = Duration::from_secs(60);

/// One `agy` model: its id (passed to `agy --model`) and display name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgyModel {
    pub id: String,
    pub label: String,
}

/// One model family: what the picker lists once, with the efforts `agy` offers for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AgyFamily {
    pub id: String,
    pub label: String,
    pub efforts: Vec<EffortLevel>,
}

impl AgyFamily {
    /// The executor model value (`agy:<family id>`) the orchestrator config stores.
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

/// The usable models grouped into families; empty when `agy` is not available.
pub fn available_families() -> Vec<AgyFamily> {
    group_families(&available_models())
}

/// `anvil agy models [--json] [--refresh]`.
pub fn print(json: bool, refresh: bool) -> Result<()> {
    let families = group_families(&load(refresh)?);
    if json {
        println!("{}", serde_json::to_string_pretty(&families)?);
        return Ok(());
    }
    if families.is_empty() {
        println!(
            "agy offers no usable models (Claude, GPT-OSS and the orchestrator model are left out)"
        );
    }
    for family in &families {
        let efforts: Vec<&str> = family.efforts.iter().map(|level| level.as_str()).collect();
        println!("{:<30} {:<28} {}", family.executor_value(), family.label, efforts.join(", "));
    }
    Ok(())
}

/// Splits `<family>-<effort>` ids; `None` when the id does not end in an effort level.
fn split_effort(id: &str) -> Option<(&str, EffortLevel)> {
    let (family, suffix) = id.rsplit_once('-')?;
    let level = EffortLevel::parse(suffix).ok().filter(|level| level.as_str() == suffix)?;
    (!family.is_empty()).then_some((family, level))
}

/// The label without its trailing ` (Effort)`.
fn family_label(label: &str) -> &str {
    match label.rsplit_once(" (") {
        Some((name, rest)) if rest.ends_with(')') && !name.is_empty() => name,
        _ => label,
    }
}

/// One family per id without its effort suffix, in order of first appearance; a model with no
/// effort suffix is its own family with no efforts.
fn group_families(models: &[AgyModel]) -> Vec<AgyFamily> {
    let mut families: Vec<AgyFamily> = Vec::new();
    for model in models {
        let (id, label, level) = match split_effort(&model.id) {
            Some((family, level)) => (family, family_label(&model.label), Some(level)),
            None => (model.id.as_str(), model.label.as_str(), None),
        };
        let index = families.iter().position(|f| f.id == id).unwrap_or_else(|| {
            families.push(AgyFamily {
                id: id.to_owned(),
                label: label.to_owned(),
                efforts: vec![],
            });
            families.len() - 1
        });
        if let Some(level) = level
            && !families[index].efforts.contains(&level)
        {
            families[index].efforts.push(level);
        }
    }
    for family in &mut families {
        family.efforts.sort_by_key(|level| EffortLevel::ALL.iter().position(|l| l == level));
    }
    families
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
        .filter(is_usable)
        .collect()
}

/// A valid `agy` model id outside the excluded families.
fn is_usable(model: &AgyModel) -> bool {
    is_agy_model_id(&model.id)
        && !EXCLUDED_PREFIXES.iter().any(|prefix| model.id.starts_with(prefix))
}

fn cache_path() -> Option<PathBuf> {
    anvil_dir().map(|dir| dir.join("agy-models.json"))
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn read_cache() -> Option<Vec<AgyModel>> {
    let cache: Cache = serde_json::from_str(&fs::read_to_string(cache_path()?).ok()?).ok()?;
    fresh_models(cache, now_secs())
}

/// The cache's usable models when it is under a day old; the filter also covers caches written
/// before an exclusion was added.
fn fresh_models(cache: Cache, now: u64) -> Option<Vec<AgyModel>> {
    (now.saturating_sub(cache.fetched_at) < CACHE_TTL.as_secs())
        .then(|| cache.models.into_iter().filter(is_usable).collect())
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
    fn claude_gpt_oss_and_orchestrator_models_are_left_out() {
        let stdout = "Fetching available models...\n\
            gemini-4-neon-high\tGemini 4 Neon (High)\n\
            gemini-3.8-flash-low\tGemini 3.8 Flash (Low)\n\
            gemini-pro-orchestrator\tOrchestrator (Carbon)\n\
            gemini-pro-orchestrator-high\tOrchestrator (High)\n\
            claude-opus-5-5-high\tClaude Opus 5.5 (High)\n\
            claude-sonnet-5-5-low\tClaude Sonnet 5.5 (Low)\n\
            gpt-oss-120b-medium\tGPT-OSS 120B (Medium)\n\
            bad id\tBroken\n";
        let models = parse_models(stdout);
        let ids: Vec<&str> = models.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["gemini-4-neon-high", "gemini-3.8-flash-low"]);
        assert_eq!(models[0].label, "Gemini 4 Neon (High)");
    }

    fn model(id: &str, label: &str) -> AgyModel {
        AgyModel { id: id.to_owned(), label: label.to_owned() }
    }

    #[test]
    fn cached_models_go_through_the_same_filter() {
        let models = vec![
            model("gemini-4-neon-high", "Gemini 4 Neon (High)"),
            model("gemini-pro-orchestrator", "Orchestrator (Carbon)"),
            model("claude-opus-5-5-high", "Claude Opus 5.5 (High)"),
        ];
        let fresh = fresh_models(Cache { fetched_at: 1000, models: models.clone() }, 1500);
        assert_eq!(fresh, Some(vec![models[0].clone()]));
        let stale = fresh_models(Cache { fetched_at: 1000, models }, 1000 + 24 * 60 * 60);
        assert_eq!(stale, None);
    }

    #[test]
    fn efforts_are_grouped_into_one_family_in_effort_order() {
        let families = group_families(&[
            model("gemini-4-neon-xhigh", "Gemini 4 Neon (XHigh)"),
            model("gemini-4-neon-low", "Gemini 4 Neon (Low)"),
            model("gemini-4-neon-high", "Gemini 4 Neon (High)"),
            model("gemini-4-neon-low", "Gemini 4 Neon (Low)"),
            model("gemini-3.8-flash-medium", "Gemini 3.8 Flash (Medium)"),
        ]);
        let ids: Vec<&str> = families.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, ["gemini-4-neon", "gemini-3.8-flash"]);
        assert_eq!(families[0].label, "Gemini 4 Neon");
        assert_eq!(
            families[0].efforts,
            [EffortLevel::Low, EffortLevel::High, EffortLevel::Xhigh],
            "ordered and deduped"
        );
        assert_eq!(families[0].executor_value(), "agy:gemini-4-neon");
        assert_eq!(families[1].efforts, [EffortLevel::Medium]);
    }

    #[test]
    fn a_model_without_an_effort_suffix_is_its_own_family() {
        let families = group_families(&[
            model("gemini-pro-orchestrator", "Orchestrator (Carbon)"),
            model("-high", "Odd"),
            model("flash-turbo", "Flash"),
        ]);
        let ids: Vec<&str> = families.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, ["gemini-pro-orchestrator", "-high", "flash-turbo"]);
        assert_eq!(families[0].label, "Orchestrator (Carbon)");
        assert!(families.iter().all(|f| f.efforts.is_empty()));
    }

    #[test]
    fn family_labels_lose_only_a_trailing_parenthesis() {
        assert_eq!(family_label("Gemini 4 Neon (High)"), "Gemini 4 Neon");
        assert_eq!(family_label("Gemini (Pro) 2 (Low)"), "Gemini (Pro) 2");
        assert_eq!(family_label("Plain"), "Plain");
        assert_eq!(family_label("(High)"), "(High)");
    }
}
