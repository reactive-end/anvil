//! Importing feature lists into the task ledger and exporting it.

use super::*;

pub(super) fn cmd_import(
    root: &Path,
    file: Option<PathBuf>,
    explicit_group: Option<&str>,
    flat: bool,
    force_tui: bool,
    force: bool,
    author: Option<&str>,
) -> Result<()> {
    let src_path = match file {
        Some(path) => path,
        None => match file_picker::pick_json_file(root, force_tui)? {
            PromptOutcome::Confirmed(path) => path,
            PromptOutcome::Cancelled => return Err(ExitCodeError::silent(130).into()),
        },
    };
    let raw = fs::read_to_string(&src_path)
        .with_context(|| format!("failed to read {}", src_path.display()))?;
    let list = parse_feature_list_json(&raw)?;
    let target_repo = resolve_import_target_repo(root, list.project.as_deref())?;
    let target_group = resolve_import_group(&target_repo, &src_path, &list, explicit_group, flat)?;
    let report =
        import_feature_list_in_group(&target_repo, &list, target_group.as_deref(), author, force)?;

    let dest_label = match target_group.as_deref() {
        Some(g) => format!("{}/.harness/tasks/{g}/", target_repo.display()),
        None => format!("{}/.harness/tasks/", target_repo.display()),
    };
    println!("{} {} {}", ui::green("✓"), ui::green("imported tasks into"), ui::bold(&dest_label));
    if let Some(proj) = report.project.as_deref() {
        ui::print_kv("project", &ui::cyan(proj));
    }
    ui::print_kv(
        "changes",
        &format!(
            "imported={}  updated={}  skipped={}  total={}",
            report.imported, report.updated, report.skipped, report.total_tasks
        ),
    );
    Ok(())
}

pub(super) fn resolve_import_group(
    target_repo: &Path,
    src_path: &Path,
    list: &ImportedFeatureList,
    explicit_group: Option<&str>,
    flat: bool,
) -> Result<Option<String>> {
    if flat {
        return Ok(None);
    }
    if let Some(g) = explicit_group {
        return sanitize_group_name(g).map(Some);
    }
    if !prompt::is_interactive_tui() {
        return Ok(None);
    }

    let suggested = suggest_group_name(src_path, list);
    let existing_groups = list_task_groups(target_repo);
    let default_idx = usize::from(list.project.is_none() && existing_groups.is_empty());
    let opts = [
        SelectOption::new(
            "Subdirectory .harness/tasks/<name>/",
            format!("grouped by module (default: {suggested})"),
        ),
        SelectOption::new("Directly in .harness/tasks/", "flat root folder (no subdirectory)"),
    ];
    let title = format!("Where should these {} tasks be stored?", list.features.len());
    match prompt::select(
        &title,
        "Task location",
        Some("Use a subdirectory if multiple modules share IDs like F001"),
        &opts,
        default_idx,
    )? {
        PromptOutcome::Cancelled => Err(ExitCodeError::silent(130).into()),
        PromptOutcome::Confirmed(1) => Ok(None),
        PromptOutcome::Confirmed(_) => {
            match prompt::text_input(
                "Subdirectory name under .harness/tasks/",
                "Task group",
                &suggested,
            )? {
                PromptOutcome::Confirmed(name) => sanitize_group_name(&name).map(Some),
                PromptOutcome::Cancelled => Err(ExitCodeError::silent(130).into()),
            }
        }
    }
}

pub(super) fn suggest_group_name(src_path: &Path, list: &ImportedFeatureList) -> String {
    if let Some(proj) = list.project.as_deref()
        && let Ok(clean) = sanitize_group_name(proj)
    {
        return clean;
    }
    if let Some(parent) = src_path.parent().and_then(|p| p.file_name()).and_then(|s| s.to_str())
        && !matches!(parent.to_ascii_lowercase().as_str(), "tasks" | ".harness" | "harness")
        && let Ok(clean) = sanitize_group_name(parent)
    {
        return clean;
    }
    "features".to_owned()
}

pub(super) fn resolve_import_target_repo(root: &Path, project: Option<&str>) -> Result<PathBuf> {
    if root.join(".harness").is_dir() {
        return Ok(root.to_path_buf());
    }
    let subrepos = discover_initialized_subrepos(root);
    if subrepos.is_empty() {
        return Ok(root.to_path_buf());
    }
    let default_idx = find_project_match_idx(&subrepos, project).unwrap_or(0);
    if prompt::is_interactive_tui() {
        let opts: Vec<SelectOption> = subrepos
            .iter()
            .map(|(name, dir)| SelectOption::new(name.as_str(), dir.display().to_string()))
            .collect();
        let subtitle = project
            .map(|p| format!("Feature list project `{p}` · umbrella root has multiple repos"))
            .unwrap_or_else(|| "Umbrella workspace root has multiple initialized repos".to_owned());
        match prompt::select(
            "Import into which repository?",
            "Target repository",
            Some(&subtitle),
            &opts,
            default_idx,
        )? {
            PromptOutcome::Confirmed(idx) => return Ok(subrepos[idx].1.clone()),
            PromptOutcome::Cancelled => return Err(ExitCodeError::silent(130).into()),
        }
    }
    if let Some(idx) = find_project_match_idx(&subrepos, project) {
        return Ok(subrepos[idx].1.clone());
    }
    bail!("workspace root `{}` has multiple subrepos; pass `--root <subrepo>`", root.display());
}

pub(super) fn discover_initialized_subrepos(root: &Path) -> Vec<(String, PathBuf)> {
    let Ok(rd) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() && p.join(".harness/config.json").is_file() {
            let name = entry.file_name().to_string_lossy().into_owned();
            out.push((name, p));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

pub(super) fn find_project_match_idx(
    subrepos: &[(String, PathBuf)],
    project: Option<&str>,
) -> Option<usize> {
    let proj = project?.trim().to_ascii_lowercase();
    if proj.is_empty() {
        return None;
    }
    subrepos
        .iter()
        .position(|(name, _)| name.eq_ignore_ascii_case(&proj))
        .or_else(|| {
            subrepos
                .iter()
                .position(|(name, _)| name.to_ascii_lowercase().ends_with(&format!("-{proj}")))
        })
        .or_else(|| subrepos.iter().position(|(name, _)| name.to_ascii_lowercase().contains(&proj)))
}

pub(super) fn cmd_export(root: &Path, output: Option<&Path>, project: Option<&str>) -> Result<()> {
    let payload = export_feature_list(root, project)?;
    let mut json = serde_json::to_string_pretty(&payload)?;
    json.push('\n');
    if let Some(path) = output {
        fs::write(path, json.as_bytes())
            .with_context(|| format!("failed to write {}", path.display()))?;
        println!("{} exported {}", ui::green("✓"), ui::cyan(&path.display().to_string()));
    } else {
        print!("{json}");
    }
    Ok(())
}
