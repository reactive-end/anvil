//! Schema and persistence for `.harness/config.json`.

pub mod architecture;
pub mod commit_intent;
pub mod db;
pub mod docs;
pub mod hooks;
pub mod isolation;
pub mod issues;
pub mod orchestrator;
pub mod prereqs;
pub mod prompt_assist;
pub mod qa;
pub mod replies;
pub mod search;
pub mod security_guard;
pub mod self_update;
pub mod share;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use architecture::ArchitectureConfig;
use db::DbConfig;
use docs::DocsConfig;
use orchestrator::OrchestratorConfig;
use prereqs::PrerequisitesConfig;
use qa::QaConfig;
use search::SearchConfig;
use security_guard::SecurityGuardConfig;

mod defaults;
mod kinds;

use defaults::*;
pub use kinds::*;

/// The copy of the last config that loaded, relative to the repository root. The guard protects it
/// from the agent like the config itself.
pub const LAST_GOOD_FILE: &str = ".harness/.state/config.last-good.json";

/// Configuration for a single repository or subrepo within a multi-repo workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubrepoConfig {
    pub name: String,
    pub path: String,
    #[serde(default)]
    pub stacks: Vec<StackKind>,
    #[serde(default)]
    pub tools: Vec<ToolKind>,
    #[serde(default)]
    pub sonar_enabled: bool,
}

/// Latency and context-budget limits for Tier 0/1/2 execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TierBudgets {
    #[serde(default = "default_tier0_ms")]
    pub tier0_ms: u64,
    /// Latency target for a Tier 1 pass.
    #[serde(default = "default_tier1_secs")]
    pub tier1_secs: u64,
    /// Hard wall-clock limit per Tier 1 typecheck or test process (cold builds included).
    #[serde(default = "default_tier1_timeout_secs")]
    pub tier1_timeout_secs: u64,
    #[serde(default = "default_max_lines")]
    pub compressor_max_lines: usize,
    #[serde(default = "default_max_tokens")]
    pub compressor_max_tokens: usize,
}

impl Default for TierBudgets {
    fn default() -> Self {
        Self {
            tier0_ms: default_tier0_ms(),
            tier1_secs: default_tier1_secs(),
            tier1_timeout_secs: default_tier1_timeout_secs(),
            compressor_max_lines: default_max_lines(),
            compressor_max_tokens: default_max_tokens(),
        }
    }
}

impl TierBudgets {
    /// Returns the hard per-process Tier 1 timeout, never below the latency target.
    pub fn tier1_timeout(&self) -> Duration {
        Duration::from_secs(self.tier1_timeout_secs.max(self.tier1_secs).max(5))
    }
}

/// Web visual QA driver selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WebQaDriver {
    #[default]
    Unconfigured,
    ChromeDevTools,
    Playwright,
    Browser,
    Skip,
}

/// Mobile visual QA driver selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MobileQaDriver {
    #[default]
    Unconfigured,
    AdbMobileMcp,
    Roborazzi,
    Maestro,
    Skip,
}

/// Visual QA driver preferences persisted per repository.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct QaDriverConfig {
    #[serde(default)]
    pub web: WebQaDriver,
    #[serde(default)]
    pub mobile: MobileQaDriver,
}

/// Architecture boundary rule forbidding imports from `from_glob` into `forbid_glob`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundaryRule {
    pub name: String,
    pub from_glob: String,
    pub forbid_glob: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Opt-in local SonarQube integration configuration (`enabled = false` by default).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SonarConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_key: Option<String>,
    #[serde(default = "default_sonar_token_env")]
    pub token_env: String,
    #[serde(default = "default_cognitive_max")]
    pub cognitive_complexity_max: usize,
    #[serde(default = "default_duplication_min_lines")]
    pub duplication_min_lines: usize,
}

impl Default for SonarConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            host_url: None,
            project_key: None,
            token_env: default_sonar_token_env(),
            cognitive_complexity_max: default_cognitive_max(),
            duplication_min_lines: default_duplication_min_lines(),
        }
    }
}

/// Configurable thresholds for `PreToolUse` Token Guard file read checks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenGuardConfig {
    #[serde(default = "default_tg_max_text_lines")]
    pub max_text_lines: usize,
    #[serde(default = "default_tg_max_read_lines")]
    pub max_read_lines: usize,
    #[serde(default = "default_tg_max_noise_read_lines")]
    pub max_noise_read_lines: usize,
    #[serde(default = "default_tg_max_binary_bytes")]
    pub max_binary_bytes: u64,
    #[serde(default = "default_tg_max_pdf_bytes")]
    pub max_pdf_bytes: u64,
    #[serde(default = "default_tg_max_pdf_pages")]
    pub max_pdf_pages: usize,
}

impl Default for TokenGuardConfig {
    fn default() -> Self {
        Self {
            max_text_lines: default_tg_max_text_lines(),
            max_read_lines: default_tg_max_read_lines(),
            max_noise_read_lines: default_tg_max_noise_read_lines(),
            max_binary_bytes: default_tg_max_binary_bytes(),
            max_pdf_bytes: default_tg_max_pdf_bytes(),
            max_pdf_pages: default_tg_max_pdf_pages(),
        }
    }
}

/// Keys that now live elsewhere (`prompt_assist` is a user setting); dropped on load, not kept.
const RETIRED_KEYS: &[&str] = &["prompt_assist"];

/// Root entries detected when a config is loaded. Derived from the files on disk, so two configs
/// with the same settings are equal whatever was detected.
#[derive(Debug, Clone, Default)]
pub struct DetectedRootEntries(pub Vec<String>);

impl PartialEq for DetectedRootEntries {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Eq for DetectedRootEntries {}

/// Top-level `.harness/config.json` configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnvilConfig {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub stacks: Vec<StackKind>,
    #[serde(default)]
    pub tools: Vec<ToolKind>,
    #[serde(default)]
    pub subrepos: Vec<SubrepoConfig>,
    #[serde(default)]
    pub tier_budgets: TierBudgets,
    #[serde(default = "default_root_allowlist")]
    pub root_allowlist: Vec<String>,
    #[serde(default = "default_circuit_breaker_limit")]
    pub circuit_breaker_limit: u32,
    #[serde(default = "default_deps_max_age_months")]
    pub deps_max_age_months: u32,
    /// Query OSV.dev for vulnerabilities in Tier 2; without an answer the audit is unverified.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub deps_check_osv: bool,
    #[serde(default)]
    pub qa_driver: QaDriverConfig,
    /// Web app under test: URL, start command, flows directory, visual diff threshold.
    #[serde(default, skip_serializing_if = "QaConfig::is_default")]
    pub qa: QaConfig,
    /// Google MCP Toolbox for Databases: database checks for API scenarios and an optional MCP server.
    #[serde(default, skip_serializing_if = "DbConfig::is_default")]
    pub db: DbConfig,
    #[serde(default)]
    pub adapters: AdapterTarget,
    #[serde(default = "default_allowed_escapes")]
    pub allowed_escapes: Vec<String>,
    #[serde(default)]
    pub boundaries: Vec<BoundaryRule>,
    #[serde(default)]
    pub forbid_import_cycles: bool,
    /// Architecture style presets, expanded into import rules at check time (`anvil architecture`).
    #[serde(default, skip_serializing_if = "ArchitectureConfig::is_default")]
    pub architecture: ArchitectureConfig,
    #[serde(default)]
    pub sonar: SonarConfig,
    /// Normalized-line window of the duplication check; falls back to `sonar.duplication_min_lines`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duplication_min_lines: Option<usize>,
    #[serde(default)]
    pub token_guard: TokenGuardConfig,
    /// Destructive-command policy of the `PreToolUse` security guard.
    #[serde(default)]
    pub security_guard: SecurityGuardConfig,
    /// Engine behind `anvil grep` and the MCP `grep` tool.
    #[serde(default)]
    pub search: SearchConfig,
    /// What the agent hooks do when they fail and with long shell output.
    #[serde(default, skip_serializing_if = "hooks::HooksConfig::is_default")]
    pub hooks: hooks::HooksConfig,
    /// How strictly the agent is kept inside this repository.
    #[serde(default, skip_serializing_if = "isolation::IsolationConfig::is_default")]
    pub isolation: isolation::IsolationConfig,
    /// When a commit must say how many files it removes.
    #[serde(default, skip_serializing_if = "commit_intent::CommitIntentConfig::is_default")]
    pub commit_intent: commit_intent::CommitIntentConfig,
    /// Which Anvil-generated files (skills, tasks) are committed for the team; none by default.
    #[serde(default, skip_serializing_if = "share::ShareConfig::is_default")]
    pub share: share::ShareConfig,
    /// Living documentation (OKF bundles under `.harness/docs/`).
    #[serde(default)]
    pub docs: DocsConfig,
    /// What a machine needs to work on the project (`anvil prereqs`).
    #[serde(default, skip_serializing_if = "PrerequisitesConfig::is_empty")]
    pub prerequisites: PrerequisitesConfig,
    /// Orchestrator/executor model pair; absent until `anvil orchestrator setup` runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orchestrator: Option<OrchestratorConfig>,
    /// Language of the messages Anvil shows the user (`en`, `es`); detected when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Keys this version does not know; `save` writes them back unchanged.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
    /// Root entries the stacks found at load time need (`vite.config.*` for a Vite app the
    /// repository gained after `anvil init`); allowed by the root rule, never saved.
    #[serde(skip)]
    pub detected_root_entries: DetectedRootEntries,
}

impl Default for AnvilConfig {
    fn default() -> Self {
        Self {
            version: default_version(),
            stacks: Vec::new(),
            tools: Vec::new(),
            subrepos: Vec::new(),
            tier_budgets: TierBudgets::default(),
            root_allowlist: default_root_allowlist(),
            circuit_breaker_limit: default_circuit_breaker_limit(),
            deps_max_age_months: default_deps_max_age_months(),
            deps_check_osv: true,
            qa_driver: QaDriverConfig::default(),
            qa: QaConfig::default(),
            db: DbConfig::default(),
            adapters: AdapterTarget::default(),
            allowed_escapes: default_allowed_escapes(),
            boundaries: Vec::new(),
            forbid_import_cycles: false,
            architecture: ArchitectureConfig::default(),
            sonar: SonarConfig::default(),
            duplication_min_lines: None,
            token_guard: TokenGuardConfig::default(),
            security_guard: SecurityGuardConfig::default(),
            search: SearchConfig::default(),
            hooks: hooks::HooksConfig::default(),
            isolation: isolation::IsolationConfig::default(),
            commit_intent: commit_intent::CommitIntentConfig::default(),
            share: share::ShareConfig::default(),
            docs: DocsConfig::default(),
            prerequisites: PrerequisitesConfig::default(),
            orchestrator: None,
            language: None,
            extra: serde_json::Map::new(),
            detected_root_entries: DetectedRootEntries::default(),
        }
    }
}

impl AnvilConfig {
    /// Window of normalized lines the duplication check compares (at least 4).
    pub fn duplication_window(&self) -> usize {
        self.duplication_min_lines.unwrap_or(self.sonar.duplication_min_lines).max(4)
    }

    /// Returns the canonical path to `.harness/config.json`.
    pub fn path(repo_root: &Path) -> PathBuf {
        repo_root.join(".harness").join("config.json")
    }

    /// Loads `.harness/config.json`, failing if the file does not exist or is invalid.
    pub fn load(repo_root: &Path) -> Result<Self> {
        let path = Self::path(repo_root);
        let raw = fs::read_to_string(&path)
            .with_context(|| format!("failed to read config at {}", path.display()))?;
        Self::parse(repo_root, &raw)
            .with_context(|| format!("failed to parse JSON config at {}", path.display()))
    }

    fn parse(repo_root: &Path, raw: &str) -> Result<Self> {
        let clean = raw.strip_prefix('\u{feff}').unwrap_or(raw);
        let mut config: Self = serde_json::from_str(clean)?;
        for retired in RETIRED_KEYS {
            config.extra.remove(*retired);
        }
        let mut stacks = config.stacks.clone();
        for stack in crate::stack_detector::detect_dir_stacks(repo_root) {
            if !stacks.contains(&stack) {
                stacks.push(stack);
            }
        }
        config.detected_root_entries =
            DetectedRootEntries(crate::stack_detector::stack_root_entries(&stacks));
        Ok(config)
    }

    /// Loads `.harness/config.json` if present, or returns defaults when absent.
    pub fn load_or_default(repo_root: &Path) -> Result<Self> {
        let path = Self::path(repo_root);
        if !path.exists() {
            return Ok(Self::default());
        }
        Self::load(repo_root)
    }

    /// Keeps a copy of the config the hooks just loaded, for when a later edit breaks the file.
    /// Best effort: without the copy the hooks fall back to the defaults.
    pub fn keep_last_good(repo_root: &Path) {
        let copy = repo_root.join(LAST_GOOD_FILE);
        let Ok(current) = fs::read(Self::path(repo_root)) else {
            return;
        };
        if fs::read(&copy).ok().as_ref() != Some(&current) {
            let _ = crate::fs_util::atomic_write(&copy, &current);
        }
    }

    /// The config kept by [`AnvilConfig::keep_last_good`], when there is one that still loads.
    pub fn load_last_good(repo_root: &Path) -> Option<Self> {
        let raw = fs::read_to_string(repo_root.join(LAST_GOOD_FILE)).ok()?;
        Self::parse(repo_root, &raw).ok()
    }

    /// Serializes and writes `.harness/config.json`, creating `.harness/` if needed.
    pub fn save(&self, repo_root: &Path) -> Result<()> {
        let path = Self::path(repo_root);
        let json = serde_json::to_string_pretty(self).context("failed to serialize config")?;
        crate::fs_util::atomic_write(&path, format!("{json}\n").as_bytes())
    }
}
