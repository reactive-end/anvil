//! Monorepo and umbrella layouts: picking the layout and initializing the root and its child repositories.

use super::*;

pub(super) struct MultiInitCtx<'a> {
    pub(super) root: &'a Path,
    pub(super) child_repos: &'a [&'a DetectedRepo],
    pub(super) explicit_adapter: Option<AdapterTarget>,
    pub(super) git_hooks: bool,
    pub(super) sonar_mode: SonarInitMode,
    pub(super) arch_mode: architecture::ArchMode,
    pub(super) interactive: bool,
    pub(super) use_tui: bool,
}

pub(super) fn resolve_workspace_layout(
    root: &Path,
    child_repos: &[&DetectedRepo],
    mode: LayoutMode,
    reader: &mut dyn BufRead,
    interactive: bool,
    use_tui: bool,
) -> Result<WorkspaceLayout> {
    match mode {
        LayoutMode::Monorepo => return Ok(WorkspaceLayout::Monorepo),
        LayoutMode::MultiRepo => return Ok(WorkspaceLayout::MultiRepo),
        LayoutMode::Auto => {}
    }
    let root_has_git = root.join(".git").exists();
    let any_child_has_git =
        child_repos.iter().any(|r| root.join(&r.rel_path).join(".git").exists());
    let default_layout = if root_has_git && !any_child_has_git {
        WorkspaceLayout::Monorepo
    } else {
        WorkspaceLayout::MultiRepo
    };
    if !interactive {
        return Ok(default_layout);
    }
    let names = child_repos.iter().map(|r| r.rel_path.as_str()).collect::<Vec<_>>().join(", ");
    if use_tui {
        return resolve_layout_tui(child_repos.len(), &names, default_layout);
    }
    resolve_layout_text(&names, default_layout, reader)
}

pub(super) fn resolve_layout_tui(
    count: usize,
    names: &str,
    default_layout: WorkspaceLayout,
) -> Result<WorkspaceLayout> {
    let options = [
        SelectOption::new(
            "Independent repos in one folder",
            "thin umbrella root + .harness/ per repo",
        ),
        SelectOption::new("Monorepo", "single .harness/ and tasks.json at root"),
    ];
    let default_idx = usize::from(default_layout == WorkspaceLayout::Monorepo);
    let sub = format!("Detected {count} projects: {names}");
    match prompt::select(
        "How should Anvil manage this workspace?",
        "Workspace layout",
        Some(&sub),
        &options,
        default_idx,
    )? {
        PromptOutcome::Confirmed(1) => Ok(WorkspaceLayout::Monorepo),
        PromptOutcome::Confirmed(_) => Ok(WorkspaceLayout::MultiRepo),
        PromptOutcome::Cancelled => Err(ExitCodeError::silent(130).into()),
    }
}

pub(super) fn resolve_layout_text(
    names: &str,
    default_layout: WorkspaceLayout,
    reader: &mut dyn BufRead,
) -> Result<WorkspaceLayout> {
    let def_num = if default_layout == WorkspaceLayout::Monorepo { "1" } else { "2" };
    println!("Multiple projects detected: {names}");
    println!("How should Anvil manage this workspace?");
    println!("  [1] Monorepo (single .harness/ and tasks.json at root)");
    println!("  [2] Independent repos in one folder (thin umbrella root + .harness/ per repo)");
    print!("Select layout [1/2] (default: {def_num}): ");
    io::stdout().flush()?;
    let mut ans = String::new();
    let _ = reader.read_line(&mut ans)?;
    match ans.trim().to_ascii_lowercase().as_str() {
        "1" | "m" | "monorepo" => Ok(WorkspaceLayout::Monorepo),
        "2" | "i" | "multi" | "multi-repo" => Ok(WorkspaceLayout::MultiRepo),
        _ => Ok(default_layout),
    }
}

pub(super) fn init_monorepo_root(ctx: &MultiInitCtx<'_>, reader: &mut dyn BufRead) -> Result<()> {
    let mut sonar_configs: Vec<Option<SonarConfig>> =
        if ctx.sonar_mode == SonarInitMode::Auto && ctx.use_tui {
            let mut targets = Vec::with_capacity(1 + ctx.child_repos.len());
            targets.push((
                "monorepo root".to_owned(),
                ctx.root.to_path_buf(),
                "root workspace".to_owned(),
            ));
            for r in ctx.child_repos {
                targets.push((
                    r.rel_path.clone(),
                    ctx.root.join(&r.rel_path),
                    format_debug_list(&r.stacks),
                ));
            }
            let cfgs = resolve_multi_sonar_tui(&targets)?;
            println!();
            cfgs.into_iter().map(Some).collect()
        } else {
            let mut cfgs = Vec::with_capacity(1 + ctx.child_repos.len());
            cfgs.push(prompt_sonar_for_repo_opt(
                "monorepo root",
                ctx.root,
                ctx.sonar_mode,
                reader,
                ctx.interactive,
            )?);
            for r in ctx.child_repos {
                let sub_dir = ctx.root.join(&r.rel_path);
                let label = format!("subproject `{}`", r.rel_path);
                cfgs.push(prompt_sonar_for_repo_opt(
                    &label,
                    &sub_dir,
                    ctx.sonar_mode,
                    reader,
                    ctx.interactive,
                )?);
            }
            cfgs
        };
    let root_sonar = sonar_configs.drain(..1).next().flatten();
    let arch_plan = plan_monorepo_architecture(ctx, reader)?;
    let mut root_config = init_single_repo(
        ctx.root,
        ctx.explicit_adapter,
        ctx.git_hooks,
        root_sonar,
        &arch_plan,
        "anvil monorepo initialized at",
    )?;
    for (repo, sub_sonar) in ctx.child_repos.iter().zip(sonar_configs) {
        if let Some(sub_s) = sub_sonar
            && let Some(sub_entry) =
                root_config.subrepos.iter_mut().find(|s| s.path == repo.rel_path)
        {
            sub_entry.sonar_enabled = sub_s.enabled;
        }
    }
    root_config.save(ctx.root)
}

/// Architecture choices of a monorepo: its children, plus the root when it has its own `src/`.
pub(super) fn plan_monorepo_architecture(
    ctx: &MultiInitCtx<'_>,
    reader: &mut dyn BufRead,
) -> Result<architecture::ArchPlan> {
    let root_config = AnvilConfig::load_or_default(ctx.root)?;
    let mut candidates = Vec::new();
    if ctx.root.join("src").is_dir() {
        candidates.push(architecture::Candidate::root("monorepo root", ctx.root)?);
    }
    for repo in ctx.child_repos {
        let dir = ctx.root.join(&repo.rel_path);
        candidates.push(architecture::Candidate::subrepo(
            &repo.rel_path,
            &repo.name,
            &dir,
            &repo.stacks,
            &root_config,
        ));
    }
    let mut stdout = io::stdout();
    let mut io = architecture::PromptIo {
        interactive: ctx.interactive,
        use_tui: ctx.use_tui,
        reader: &mut *reader,
        writer: &mut stdout,
    };
    architecture::plan(ctx.arch_mode, &candidates, &mut io)
}

pub(super) fn resolve_umbrella_sonar_configs(
    ctx: &MultiInitCtx<'_>,
    reader: &mut dyn BufRead,
) -> Result<Vec<Option<SonarConfig>>> {
    if ctx.sonar_mode == SonarInitMode::Auto && ctx.use_tui {
        let targets: Vec<(String, std::path::PathBuf, String)> = ctx
            .child_repos
            .iter()
            .map(|r| (r.rel_path.clone(), ctx.root.join(&r.rel_path), format_debug_list(&r.stacks)))
            .collect();
        let cfgs = resolve_multi_sonar_tui(&targets)?;
        println!();
        return Ok(cfgs.into_iter().map(Some).collect());
    }
    let mut cfgs = Vec::with_capacity(ctx.child_repos.len());
    for repo in ctx.child_repos {
        let sub_dir = ctx.root.join(&repo.rel_path);
        if !sub_dir.is_dir() {
            cfgs.push(None);
            continue;
        }
        let label = format!("subproject `{}`", repo.rel_path);
        cfgs.push(prompt_sonar_for_repo_opt(
            &label,
            &sub_dir,
            ctx.sonar_mode,
            reader,
            ctx.interactive,
        )?);
    }
    Ok(cfgs)
}

pub(super) fn init_thin_umbrella(ctx: &MultiInitCtx<'_>, reader: &mut dyn BufRead) -> Result<()> {
    let sonar_configs = resolve_umbrella_sonar_configs(ctx, reader)?;

    let umbrella_list: Vec<UmbrellaSubrepo> = ctx
        .child_repos
        .iter()
        .map(|r| UmbrellaSubrepo {
            rel_path: r.rel_path.clone(),
            abs_path: ctx.root.join(&r.rel_path),
            stacks: r.stacks.clone(),
        })
        .collect();
    let (adapter_target, report) =
        sync::init_umbrella_root(ctx.root, ctx.explicit_adapter, &umbrella_list)?;
    println!(
        "{} {} {}",
        ui::green("✓"),
        ui::green("anvil thin umbrella initialized at"),
        ui::bold(&ctx.root.display().to_string())
    );
    ui::print_kv("layout", "multi-repo (thin root: no duplicate .harness/ or tasks.json)");
    ui::print_kv(
        "adapters",
        &format!("{adapter_target:?} (files_written={})", report.written_files.len()),
    );
    if ui::colors_enabled() {
        println!();
    }

    let mut plans = Vec::with_capacity(ctx.child_repos.len());
    for repo in ctx.child_repos {
        let sub_dir = ctx.root.join(&repo.rel_path);
        let candidate = architecture::Candidate::root(&repo.rel_path, &sub_dir)?;
        let mut stdout = io::stdout();
        let mut io = architecture::PromptIo {
            interactive: ctx.interactive,
            use_tui: ctx.use_tui,
            reader: &mut *reader,
            writer: &mut stdout,
        };
        plans.push(architecture::plan(ctx.arch_mode, &[candidate], &mut io)?);
    }

    for ((repo, sub_sonar), arch_plan) in ctx.child_repos.iter().zip(sonar_configs).zip(&plans) {
        let sub_dir = ctx.root.join(&repo.rel_path);
        if !sub_dir.is_dir() {
            continue;
        }
        let _ = init_single_repo(
            &sub_dir,
            Some(adapter_target),
            ctx.git_hooks,
            sub_sonar,
            arch_plan,
            &format!("repo {} initialized at", repo.rel_path),
        )?;
    }
    Ok(())
}
