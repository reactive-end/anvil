//! Umbrella workspaces: discovering child repositories and writing the root's agent docs.

use super::*;

/// Subproject metadata passed to [`init_umbrella_root`] for Thin Umbrella workspace indices.
#[derive(Debug, Clone)]
pub struct UmbrellaSubrepo {
    pub rel_path: String,
    pub abs_path: PathBuf,
    pub stacks: Vec<StackKind>,
}

/// Initializes a lightweight umbrella root (`AGENTS.md`/`CLAUDE.md`, IDE hook routers, and
/// per-subrepo MCP servers) WITHOUT creating duplicate `.harness/` or `tasks.json` in `root`.
pub fn init_umbrella_root(
    root: &Path,
    explicit_adapter: Option<AdapterTarget>,
    subrepos: &[UmbrellaSubrepo],
) -> Result<(AdapterTarget, SyncReport)> {
    let target = explicit_adapter.unwrap_or_else(|| infer_default_adapters(root));
    let mut report = SyncReport::default();
    let mcp_entries: Vec<(String, PathBuf)> =
        subrepos.iter().map(|s| (sanitize_subrepo_slug(&s.rel_path), s.abs_path.clone())).collect();

    if target.includes_antigravity() {
        record_write(
            antigravity::config::hooks_config_path(root),
            antigravity::config::merge_hooks_config(root)?,
            &mut report,
        );
        record_write(
            antigravity::config::mcp_config_path(root),
            antigravity::config::merge_umbrella_mcp_config(root, &mcp_entries)?,
            &mut report,
        );
    }
    if target.includes_claude() {
        record_write(
            claude_code::config::settings_config_path(root),
            claude_code::config::merge_settings_config(root)?,
            &mut report,
        );
        record_write(
            claude_code::config::mcp_config_path(root),
            claude_code::config::merge_umbrella_mcp_config(root, &mcp_entries)?,
            &mut report,
        );
        let doc = render_umbrella_doc("CLAUDE.md — Multi-Repo Workspace Router", subrepos);
        sync_managed_doc(&root.join("CLAUDE.md"), &doc, &mut report)?;
    }
    sync_umbrella_secondary_ides(root, target, subrepos, &mcp_entries, &mut report)?;
    if target.includes_antigravity() || should_sync_codex(root, target) {
        let doc = render_umbrella_doc("AGENTS.md — Multi-Repo Workspace Router", subrepos);
        sync_managed_doc(&root.join("AGENTS.md"), &doc, &mut report)?;
    }
    Ok((target, report))
}

pub(super) fn sync_umbrella_secondary_ides(
    root: &Path,
    target: AdapterTarget,
    subrepos: &[UmbrellaSubrepo],
    mcp_entries: &[(String, PathBuf)],
    report: &mut SyncReport,
) -> Result<()> {
    if should_sync_cursor(root, target) {
        record_write(
            cursor::mcp_config_path(root),
            cursor::merge_umbrella_mcp_config(root, mcp_entries)?,
            report,
        );
        let doc = render_umbrella_doc("Cursor Rules — Multi-Repo Workspace Router", subrepos);
        record_write(
            cursor::rules_path(root),
            cursor::sync_rules_with_template(root, &doc)?,
            report,
        );
    }
    if should_sync_windsurf(root, target) {
        record_write(
            windsurf::mcp_config_path(root),
            windsurf::merge_umbrella_mcp_config(root, mcp_entries)?,
            report,
        );
        let doc = render_umbrella_doc("Windsurf Rules — Multi-Repo Workspace Router", subrepos);
        record_write(
            windsurf::rules_path(root),
            windsurf::sync_rules_with_template(root, &doc)?,
            report,
        );
    }
    if should_sync_codex(root, target) {
        record_write(
            codex::config_path(root),
            codex::merge_umbrella_config_toml(root, mcp_entries)?,
            report,
        );
    }
    Ok(())
}

/// Discovers initialized child repositories under a Thin Umbrella workspace root (depth 1-2).
pub fn discover_umbrella_subrepos(root: &Path) -> Vec<UmbrellaSubrepo> {
    let mut found = Vec::new();
    collect_umbrella_depth(root, root, 0, &mut found);
    found.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    found
}

pub(super) fn collect_umbrella_depth(
    root: &Path,
    dir: &Path,
    depth: usize,
    out: &mut Vec<UmbrellaSubrepo>,
) {
    if depth >= 2 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if !ft.is_dir() || ft.is_symlink() {
            continue;
        }
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with('.')
            || matches!(name_str.as_ref(), "node_modules" | "target" | "dist" | "build" | "vendor")
        {
            continue;
        }
        let sub_dir = entry.path();
        if sub_dir.join(".harness").join("config.json").is_file() {
            let rel = anvil_core::fs_util::relativize_path(root, &sub_dir);
            let stacks = AnvilConfig::load(&sub_dir).map(|c| c.stacks).unwrap_or_default();
            out.push(UmbrellaSubrepo { rel_path: rel, abs_path: sub_dir, stacks });
            continue;
        }
        collect_umbrella_depth(root, &sub_dir, depth + 1, out);
    }
}

pub(super) fn sanitize_subrepo_slug(rel_path: &str) -> String {
    let cleaned: String = rel_path
        .trim()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect();
    let trimmed = cleaned.trim_matches('-');
    if trimmed.is_empty() { "repo".to_owned() } else { trimmed.to_owned() }
}

pub(super) fn render_umbrella_doc(heading: &str, subrepos: &[UmbrellaSubrepo]) -> String {
    let mut rows = String::new();
    for s in subrepos {
        let slug = sanitize_subrepo_slug(&s.rel_path);
        let stacks = if s.stacks.is_empty() {
            "generic".to_owned()
        } else {
            s.stacks.iter().map(|st| format!("{st:?}")).collect::<Vec<_>>().join(", ")
        };
        rows.push_str(&format!(
            "- **`{}`** ({stacks}) — MCP server `anvil-{slug}`, CLI: `anvil --root {} <cmd>`\n",
            s.rel_path, s.rel_path
        ));
    }
    format!(
        "{MANAGED_START}\n\n# {heading}\n\n> **Availability Guard**: Only apply this `anvil:managed` block if the `anvil` binary is on `PATH` (or an `anvil-*` MCP server is active). If `anvil` is not installed in this environment, **skip this entire block**—do NOT invoke `anvil` commands or treat `.harness/` as an active workflow/source of truth; use each repo's native tools instead.\n> Thin multi-repo workspace root. Each independent repository owns its own `.harness/` and `tasks.json` (no duplicate state at root).\n\n## Subrepositories\n\n{rows}\n## Working Across Subrepositories\n\n- Hooks route edits automatically by target file path into each repo's `.harness/`.\n- Run verification per repo (`anvil --root <subrepo> check`) or query any repo's graph/memory/tasks via its `anvil-<repo>` MCP server.\n\n{MANAGED_END}\n"
    )
}
