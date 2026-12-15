//! `anvil init`: single-repo and multi-subproject `.harness/`, adapter, git, graph, and task setup.

mod architecture;
mod prereqs;

use std::fs;
use std::io::{self, BufRead, IsTerminal, Write};
use std::path::Path;

use anvil_adapters::sync::{self, UmbrellaSubrepo};
use anvil_core::config::{AdapterTarget, AnvilConfig, SonarConfig};
use anvil_core::sonar::parse_sonar_properties;
use anvil_core::stack_detector::{self, DetectedRepo};
use anvil_graph::CodeGraphEngine;
use anvil_tasks::{build_root_tasks_json, install_git_merge_driver};
use anyhow::{Context, Result, bail};

use crate::commands::ExitCodeError;
use crate::ui;
use crate::ui::prompt::{self, PromptOutcome, SelectOption};

mod sonar;
mod summary;
mod workspace;

use sonar::*;
use summary::*;
use workspace::*;

/// CLI parameters passed to `anvil init`.
#[derive(Debug, Clone, Copy)]
pub struct InitOptions<'a> {
    pub adapter: &'a str,
    pub git_hooks: bool,
    pub sonar: &'a str,
    pub layout: &'a str,
    pub architecture: &'a str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SonarInitMode {
    Auto,
    Yes,
    No,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LayoutMode {
    Auto,
    Monorepo,
    MultiRepo,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WorkspaceLayout {
    Monorepo,
    MultiRepo,
}

impl SonarInitMode {
    fn parse(raw: &str) -> Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" => Ok(Self::Auto),
            "yes" | "y" | "true" => Ok(Self::Yes),
            "no" | "n" | "false" => Ok(Self::No),
            other => bail!("invalid `--sonar` mode `{other}`; expected `auto`, `yes`, or `no`"),
        }
    }
}

impl LayoutMode {
    fn parse(raw: &str) -> Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" => Ok(Self::Auto),
            "monorepo" | "mono" | "1" => Ok(Self::Monorepo),
            "multi-repo" | "multirepo" | "independent" | "2" => Ok(Self::MultiRepo),
            other => bail!(
                "invalid `--layout` mode `{other}`; expected `auto`, `monorepo`, or `multi-repo`"
            ),
        }
    }
}

/// Initializes `anvil` in `root` as single-repo, monorepo, or thin-umbrella multi-repo workspace.
pub fn execute(root: &Path, opts: InitOptions<'_>) -> Result<()> {
    ui::print_banner_if_tty("Workspace Initialization");
    fs::create_dir_all(root)
        .with_context(|| format!("failed to create target directory {}", root.display()))?;

    let explicit_adapter = AdapterTarget::parse_cli(opts.adapter)?;
    let sonar_mode = SonarInitMode::parse(opts.sonar)?;
    let layout_mode = LayoutMode::parse(opts.layout)?;
    let arch_mode = architecture::ArchMode::parse(opts.architecture)?;
    let use_tui = prompt::is_interactive_tui();
    let interactive = use_tui
        || io::stdin().is_terminal()
        || std::env::var_os("ANVIL_INIT_FORCE_PROMPT").is_some();
    let stdin = io::stdin();
    let mut reader = stdin.lock();

    let detection = stack_detector::detect_workspace(root)?;
    let child_repos: Vec<&DetectedRepo> =
        detection.repos.iter().filter(|r| r.rel_path != ".").collect();

    if child_repos.is_empty() {
        let root_sonar = if sonar_mode == SonarInitMode::Auto && use_tui {
            let cfg = resolve_single_sonar_tui(root)?;
            println!();
            Some(cfg)
        } else {
            prompt_sonar_for_repo_opt("root project", root, sonar_mode, &mut reader, interactive)?
        };
        let arch_plan =
            plan_single_architecture(root, arch_mode, interactive, use_tui, &mut reader)?;
        let _ = init_single_repo(
            root,
            explicit_adapter,
            opts.git_hooks,
            root_sonar,
            &arch_plan,
            "anvil initialized at",
        )?;
        return Ok(());
    }

    let layout = resolve_workspace_layout(
        root,
        &child_repos,
        layout_mode,
        &mut reader,
        interactive,
        use_tui,
    )?;
    let ctx = MultiInitCtx {
        root,
        child_repos: &child_repos,
        explicit_adapter,
        git_hooks: opts.git_hooks,
        sonar_mode,
        arch_mode,
        interactive,
        use_tui,
    };
    match layout {
        WorkspaceLayout::Monorepo => init_monorepo_root(&ctx, &mut reader),
        WorkspaceLayout::MultiRepo => init_thin_umbrella(&ctx, &mut reader),
    }
}

fn plan_single_architecture(
    root: &Path,
    mode: architecture::ArchMode,
    interactive: bool,
    use_tui: bool,
    reader: &mut dyn BufRead,
) -> Result<architecture::ArchPlan> {
    let candidate = architecture::Candidate::root("this project", root)?;
    let mut stdout = io::stdout();
    let mut io = architecture::PromptIo { interactive, use_tui, reader, writer: &mut stdout };
    architecture::plan(mode, &[candidate], &mut io)
}

fn init_single_repo(
    dir: &Path,
    explicit_adapter: Option<AdapterTarget>,
    git_hooks: bool,
    sonar_override: Option<SonarConfig>,
    arch_plan: &architecture::ArchPlan,
    banner: &str,
) -> Result<AnvilConfig> {
    let report = sync::init_repo_with_adapter(dir, explicit_adapter)?;
    let mut config = AnvilConfig::load_or_default(dir)?;
    if let Some(sonar) = sonar_override {
        config.sonar = sonar;
        config.save(dir)?;
    }
    let architecture_line = architecture::apply(dir, &mut config, arch_plan)?;
    let prereqs_line = prereqs::detect_and_store(dir, &mut config)?;

    let merge_driver_status = if dir.join(".git").exists() {
        install_git_merge_driver(dir)?;
        "installed"
    } else {
        "skipped (no .git)"
    };
    let pre_commit_status = if git_hooks {
        if crate::commands::hook::git_install::install_git_hooks(dir)?.is_empty() {
            "unchanged/skipped"
        } else {
            "installed"
        }
    } else {
        "not requested"
    };

    let engine = CodeGraphEngine::build(dir, config.clone())?;
    let graph_bin = engine.save()?;
    let tasks = build_root_tasks_json(dir)?;
    print_init_summary(InitSummary {
        dir,
        config: &config,
        git_hooks,
        pre_commit_status,
        merge_driver_status,
        banner,
        nodes: engine.graph.nodes.len(),
        edges: engine.graph.edges.len(),
        graph_bin: &graph_bin,
        task_count: tasks.task_count,
        files_written: report.written_files.len(),
        prereqs: &prereqs_line,
        architecture: &architecture_line,
    });
    crate::commands::sync::print_notes(&report.notes);
    Ok(config)
}
