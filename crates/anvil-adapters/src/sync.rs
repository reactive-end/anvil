//! Non-destructive repository initialization and thin-adapter synchronization.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use anvil_core::config::{AdapterTarget, AnvilConfig, StackKind};
use anvil_core::fs_util::atomic_write;
use anvil_core::stack_detector;

use crate::host::HostSignals;
use crate::{
    antigravity, architecture, claude_code, codex, cursor, db_mcp, templates, web_qa, windsurf,
};

mod drift;
mod local;
mod managed;
mod umbrella;

pub use drift::{outdated_files, summarize_paths};
pub use local::{local_paths, refresh_local_files, restore_local_skills};
pub(crate) use managed::*;
pub use umbrella::*;

const MANAGED_START: &str = "<!-- anvil:managed:start -->";
pub(crate) const MANAGED_END: &str = "<!-- anvil:managed:end -->";

/// Summary of actions taken by [`init_repo`] or [`sync_repo`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncReport {
    pub created_dirs: Vec<PathBuf>,
    pub written_files: Vec<PathBuf>,
    pub preserved_skills: Vec<String>,
    /// Lines for the person: which adapters auto-detection chose and why, or a wiring warning.
    #[serde(default)]
    pub notes: Vec<String>,
}

/// Initializes `.harness/` in `repo_root` and synchronizes adapters (`auto` detection).
pub fn init_repo(repo_root: &Path) -> Result<SyncReport> {
    init_repo_with_adapter(repo_root, None)
}

/// Initializes `.harness/` in `repo_root` with an optional explicit [`AdapterTarget`].
pub fn init_repo_with_adapter(
    repo_root: &Path,
    explicit_adapter: Option<AdapterTarget>,
) -> Result<SyncReport> {
    let mut report = SyncReport::default();
    ensure_harness_skeleton(repo_root, &mut report)?;

    let config = upsert_repo_config(repo_root, explicit_adapter, &mut report)?;
    sync_into(repo_root, config.adapters, &mut report)?;
    Ok(report)
}

/// Synchronizes adapter skills, hook/MCP configs, `.gitignore`, and instructions idempotently.
pub fn sync_repo(repo_root: &Path) -> Result<SyncReport> {
    sync_repo_with_adapter(repo_root, None)
}

/// Synchronizes adapters with an optional explicit [`AdapterTarget`] override, upgrading config tools.
pub fn sync_repo_with_adapter(
    repo_root: &Path,
    explicit_adapter: Option<AdapterTarget>,
) -> Result<SyncReport> {
    let mut report = SyncReport::default();
    ensure_harness_skeleton(repo_root, &mut report)?;

    let config = upsert_repo_config(repo_root, explicit_adapter, &mut report)?;
    sync_into(repo_root, config.adapters, &mut report)?;
    Ok(report)
}

fn upsert_repo_config(
    repo_root: &Path,
    explicit_adapter: Option<AdapterTarget>,
    report: &mut SyncReport,
) -> Result<AnvilConfig> {
    let config_path = AnvilConfig::path(repo_root);
    let detection = stack_detector::detect_workspace(repo_root)?;

    let host = HostSignals::detect();
    if !config_path.exists() {
        let adapters = match explicit_adapter {
            Some(target) => target,
            None => {
                let (target, reason) = infer_adapters_with_reason(repo_root, host);
                report.notes.push(format!("adapters: {} ({reason})", target.as_str()));
                target
            }
        };
        let mut config = AnvilConfig { adapters, ..AnvilConfig::default() };
        detection.apply_to_config(&mut config);
        config.save(repo_root)?;
        report.written_files.push(config_path);
        return Ok(config);
    }

    let mut config = AnvilConfig::load(repo_root)?;
    let mut changed = detection.merge_into_config(&mut config);
    if let Some(target) = explicit_adapter
        && config.adapters != target
    {
        config.adapters = target;
        changed = true;
    }
    if changed {
        config.save(repo_root)?;
        report.written_files.push(config_path);
    }
    if explicit_adapter.is_none() && host.inside_claude_code && !config.adapters.includes_claude() {
        report.notes.push(claude_unwired_warning(config.adapters));
    }
    Ok(config)
}

/// The warning for a repository Claude Code works in but whose adapters leave Claude Code out.
pub fn claude_unwired_warning(adapters: AdapterTarget) -> String {
    format!(
        "warning: Claude Code is in use, but this repository is wired for `{}` only, so Claude Code loads none of Anvil's hooks or its MCP server. Run `anvil sync --adapter all` (or `--adapter claude`).",
        adapters.as_str()
    )
}

fn infer_default_adapters(repo_root: &Path) -> AdapterTarget {
    infer_adapters_with_reason(repo_root, HostSignals::detect()).0
}

/// The adapters for a repository without a config, and why: `ANVIL_ADAPTER`, else the repository's
/// files, with Claude Code on the machine kept wired when only `.agents/` or `AGENTS.md` (which
/// many tools read) point elsewhere.
pub fn infer_adapters_with_reason(repo_root: &Path, host: HostSignals) -> (AdapterTarget, String) {
    if let Ok(env_raw) = std::env::var("ANVIL_ADAPTER")
        && let Ok(Some(parsed)) = AdapterTarget::parse_cli(&env_raw)
    {
        return (parsed, "set by ANVIL_ADAPTER".to_owned());
    }
    let has_codex = repo_root.join(".codex").exists();
    let has_secondary =
        has_codex || repo_root.join(".cursor").exists() || repo_root.join(".windsurf").exists();
    let has_agy = repo_root.join(".agents").exists()
        || (repo_root.join("AGENTS.md").exists() && !has_secondary);
    let has_claude = repo_root.join(".claude").exists()
        || repo_root.join("CLAUDE.md").exists()
        || repo_root.join(".mcp.json").exists();
    match (has_agy, has_claude) {
        (true, false) if host.claude_code() => (
            AdapterTarget::All,
            format!(
                "`.agents/` or `AGENTS.md` found and {}: wiring both",
                host.claude_code_reason()
            ),
        ),
        (true, false) => (
            AdapterTarget::Antigravity,
            "`.agents/` or `AGENTS.md` found and no Claude Code on this machine".to_owned(),
        ),
        (false, true) => {
            (AdapterTarget::Claude, "`.claude/`, `CLAUDE.md`, or `.mcp.json` found".to_owned())
        }
        (true, true) => {
            (AdapterTarget::All, "files of both Antigravity and Claude Code found".to_owned())
        }
        (false, false) => {
            let target = infer_secondary_ide_adapter(repo_root);
            let reason = if target == AdapterTarget::All {
                "no tool-specific files found".to_owned()
            } else {
                format!("`.{}/` found", target.as_str())
            };
            (target, reason)
        }
    }
}

fn infer_secondary_ide_adapter(repo_root: &Path) -> AdapterTarget {
    let has_cursor = repo_root.join(".cursor").exists();
    let has_windsurf = repo_root.join(".windsurf").exists();
    let has_codex = repo_root.join(".codex").exists();
    match (has_cursor, has_windsurf, has_codex) {
        (true, false, false) => AdapterTarget::Cursor,
        (false, true, false) => AdapterTarget::Windsurf,
        (false, false, true) => AdapterTarget::Codex,
        _ => AdapterTarget::All,
    }
}

pub(crate) fn should_sync_cursor(repo_root: &Path, target: AdapterTarget) -> bool {
    target.includes_cursor() || (target == AdapterTarget::All && repo_root.join(".cursor").exists())
}

pub(crate) fn should_sync_windsurf(repo_root: &Path, target: AdapterTarget) -> bool {
    target.includes_windsurf()
        || (target == AdapterTarget::All && repo_root.join(".windsurf").exists())
}

pub(crate) fn should_sync_codex(repo_root: &Path, target: AdapterTarget) -> bool {
    target.includes_codex() || (target == AdapterTarget::All && repo_root.join(".codex").exists())
}

fn sync_claude(repo_root: &Path, report: &mut SyncReport) -> Result<()> {
    record_write(
        claude_code::config::settings_config_path(repo_root),
        claude_code::config::merge_settings_config(repo_root)?,
        report,
    );
    record_write(
        claude_code::config::mcp_config_path(repo_root),
        claude_code::config::merge_mcp_config(repo_root)?,
        report,
    );
    record_write(
        claude_code::agents::local_settings_path(repo_root),
        claude_code::config::approve_anvil_mcp(repo_root)?,
        report,
    );
    let config = AnvilConfig::load_or_default(repo_root)?;
    if let Some(pair) = config.orchestrator {
        report.written_files.extend(claude_code::agents::sync_agents(repo_root, &pair)?);
    }
    Ok(())
}

/// The agent docs that carry a managed block for `target`, with the template each one gets.
fn managed_docs(repo_root: &Path, target: AdapterTarget) -> Vec<(PathBuf, &'static str)> {
    let mut docs = Vec::new();
    if target.includes_claude() {
        docs.push((repo_root.join("CLAUDE.md"), templates::CLAUDE_MD));
    }
    if target.includes_antigravity() {
        docs.push((repo_root.join("AGENTS.md"), templates::AGENTS_MD));
    } else if should_sync_codex(repo_root, target) {
        docs.push((repo_root.join("AGENTS.md"), templates::CODEX_AGENTS_MD));
    }
    docs
}

/// The skills directories that get the built-in skills for `target`.
fn skill_dirs(repo_root: &Path, target: AdapterTarget) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if target.includes_antigravity() {
        dirs.push(repo_root.join(".agents").join("skills"));
    }
    if target.includes_claude() {
        dirs.push(repo_root.join(".claude").join("skills"));
    }
    if should_sync_cursor(repo_root, target) {
        dirs.push(repo_root.join(".cursor").join("skills"));
    }
    dirs
}

fn sync_into(repo_root: &Path, target: AdapterTarget, report: &mut SyncReport) -> Result<()> {
    let sync_cursor = should_sync_cursor(repo_root, target);
    let sync_windsurf = should_sync_windsurf(repo_root, target);
    let sync_codex = should_sync_codex(repo_root, target);

    sync_skills_targets(repo_root, target, report)?;

    if target.includes_antigravity() {
        record_write(
            antigravity::config::hooks_config_path(repo_root),
            antigravity::config::merge_hooks_config(repo_root)?,
            report,
        );
        record_write(
            antigravity::config::mcp_config_path(repo_root),
            antigravity::config::merge_mcp_config(repo_root)?,
            report,
        );
    }
    if target.includes_claude() {
        sync_claude(repo_root, report)?;
    }
    if sync_cursor {
        record_write(
            cursor::mcp_config_path(repo_root),
            cursor::merge_mcp_config(repo_root)?,
            report,
        );
        record_write(cursor::rules_path(repo_root), cursor::sync_rules(repo_root)?, report);
    }
    if sync_windsurf {
        record_write(
            windsurf::mcp_config_path(repo_root),
            windsurf::merge_mcp_config(repo_root)?,
            report,
        );
        record_write(windsurf::rules_path(repo_root), windsurf::sync_rules(repo_root)?, report);
    }
    if sync_codex {
        record_write(codex::config_path(repo_root), codex::merge_config_toml(repo_root)?, report);
    }
    let config = AnvilConfig::load_or_default(repo_root)?;
    for (path, template) in managed_docs(repo_root, target) {
        let doc = architecture::with_architecture(template, &config);
        sync_managed_doc(&path, &doc, report)?;
    }

    for path in web_qa::apply(repo_root, target)? {
        report.written_files.push(path);
    }
    for path in db_mcp::apply(repo_root, target)? {
        report.written_files.push(path);
    }
    sync_gitignore(repo_root, report)?;
    local::sync_local_files(repo_root, target, report)?;
    Ok(())
}

fn record_write(path: PathBuf, changed: bool, report: &mut SyncReport) {
    if changed {
        report.written_files.push(path);
    }
}

pub(crate) fn write_if_changed(path: &Path, content: &str) -> Result<bool> {
    if fs::read_to_string(path).is_ok_and(|existing| existing == content) {
        return Ok(false);
    }
    atomic_write(path, content.as_bytes())?;
    Ok(true)
}

fn ensure_dir(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir).with_context(|| format!("failed to create directory {}", dir.display()))
}

fn ensure_harness_skeleton(repo_root: &Path, report: &mut SyncReport) -> Result<()> {
    let harness = repo_root.join(".harness");
    for rel in ["rules", "candidates", "memory/chunks", "tasks", "docs", ".state"] {
        let dir = harness.join(rel);
        if !dir.exists() {
            ensure_dir(&dir)?;
            report.created_dirs.push(dir);
        }
    }
    Ok(())
}

fn sync_skills_targets(
    repo_root: &Path,
    target: AdapterTarget,
    report: &mut SyncReport,
) -> Result<()> {
    let custom_root = repo_root.join(".harness").join("skills");
    let custom_names = list_subdir_names(&custom_root)?;
    let builtin_names: BTreeSet<String> =
        templates::EMBEDDED_SKILLS.iter().map(|s| s.name.to_owned()).collect();
    let targets = skill_dirs(repo_root, target);

    let mut preserved = BTreeSet::new();
    for target_root in &targets {
        ensure_dir(target_root)?;
        for existing in list_subdir_names(target_root)? {
            if !custom_names.contains(&existing) && !builtin_names.contains(&existing) {
                preserved.insert(existing);
            }
        }
        sync_target_skill_dir(&custom_root, &custom_names, target_root, report)?;
    }
    report.preserved_skills.extend(preserved);
    Ok(())
}

fn sync_target_skill_dir(
    custom_root: &Path,
    custom_names: &BTreeSet<String>,
    target_root: &Path,
    report: &mut SyncReport,
) -> Result<()> {
    for skill in templates::EMBEDDED_SKILLS {
        if custom_names.contains(skill.name) {
            continue;
        }
        let dst = target_root.join(skill.name).join("SKILL.md");
        if write_if_changed(&dst, skill.skill_md)? {
            report.written_files.push(dst);
        }
    }
    for skill_name in custom_names {
        let src_dir = custom_root.join(skill_name);
        let dst_dir = target_root.join(skill_name);
        copy_dir_non_destructively(&src_dir, &dst_dir, report)?;
    }
    Ok(())
}

fn list_subdir_names(dir: &Path) -> Result<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    if !dir.exists() {
        return Ok(names);
    }
    for entry in fs::read_dir(dir).with_context(|| format!("failed to read {}", dir.display()))? {
        let entry = entry?;
        if entry.file_type()?.is_dir()
            && let Some(name) = entry.file_name().to_str()
        {
            names.insert(name.to_owned());
        }
    }
    Ok(names)
}

fn copy_dir_non_destructively(src: &Path, dst: &Path, report: &mut SyncReport) -> Result<()> {
    ensure_dir(dst)?;
    for entry in fs::read_dir(src).with_context(|| format!("failed to read {}", src.display()))? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir_non_destructively(&src_path, &dst_path, report)?;
        } else {
            let bytes = fs::read(&src_path)
                .with_context(|| format!("failed to read {}", src_path.display()))?;
            let unchanged = fs::read(&dst_path).is_ok_and(|existing| existing == bytes);
            if !unchanged {
                atomic_write(&dst_path, &bytes)?;
                report.written_files.push(dst_path);
            }
        }
    }
    Ok(())
}
