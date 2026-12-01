//! Subcommands for plugins, Sonar, checkpoints, worktrees, specs, Code Mode, docs, prerequisites, architecture, prompts, and the database.

use super::*;

#[derive(Debug, Subcommand)]
pub enum PluginSubcmd {
    /// Install or upgrade the Claude Code mod (`anvil-mode`) for the whole user account.
    Install,
    /// Uninstall the Claude Code mod and remove the files Anvil wrote for it.
    Uninstall,
    /// Show the embedded and installed versions and where the marketplace points.
    Status {
        /// Print machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum SonarSubcmd {
    /// Fetch opt-in SonarQube Quality Gate status via Web API.
    Status {
        #[arg(long)]
        host: Option<String>,
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        branch: Option<String>,
    },
    /// List unresolved New Code issues from SonarQube Web API.
    Issues {
        #[arg(long)]
        host: Option<String>,
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        branch: Option<String>,
        #[arg(long, default_value_t = 25)]
        limit: usize,
    },
    /// Run local `sonar` / `sonar-scanner` through Anvil's output compressor.
    Analyze {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum CheckpointSubcmd {
    /// Save an isolated working-tree snapshot into `refs/anvil/checkpoints/*`.
    Save {
        #[arg(long)]
        label: Option<String>,
    },
    /// List saved Anvil checkpoints.
    List,
    /// Restore working tree files from the latest or specified checkpoint (with safety backup).
    Rewind { target: Option<String> },
    /// Delete a specific checkpoint (`all` removes every checkpoint ref).
    Drop { target: String },
}

#[derive(Debug, Subcommand)]
pub enum WorktreeSubcmd {
    /// Create an isolated Git worktree inside `.harness/.worktrees/<name>`.
    Add {
        name: String,
        #[arg(long)]
        branch: Option<String>,
    },
    /// List active Git worktrees.
    List,
    /// Remove an isolated worktree created under `.harness/.worktrees/`.
    Remove {
        name: String,
        #[arg(long)]
        force: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum SpecSubcmd {
    /// Scaffold a deterministic verification spec under `.harness/specs/<name>.md`.
    Init { name: String },
    /// List all verification specs in `.harness/specs/`.
    List,
    /// Verify `.harness/specs/*.md` acceptance criteria against the repository.
    Check { name: Option<String> },
}

#[derive(Debug, Subcommand)]
pub enum CodeSubcmd {
    /// Execute a sandboxed Code Mode JS script (`script` or `@path/to/script.js`).
    Exec {
        script: String,
        #[arg(long, default_value_t = 32)]
        max_calls: usize,
    },
}

#[derive(Debug, Subcommand)]
pub enum DocsSubcmd {
    /// Create the OKF bundle (`index.md`, `log.md`) of each project under `.harness/docs/`; idempotent.
    Init {
        /// Project (bundle) name; defaults to `docs.project`, the repository folder, or every subrepo.
        #[arg(long)]
        project: Option<String>,
    },
    /// Create a module concept `<module>/overview.md` with the standard sections.
    New {
        /// Module path inside the bundle, e.g. `orders` or `core/config`.
        module: String,
        /// Repo-relative globs of the code the concept documents (`x-anvil-paths`).
        #[arg(long, num_args = 1.., required = true)]
        paths: Vec<String>,
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        description: Option<String>,
    },
    /// Create a concept for every code module that has none yet, using the code graph.
    Scaffold {
        #[arg(long)]
        project: Option<String>,
        /// Levels below the project root that count as a module (containers such as `crates/` and
        /// source roots such as `src/` are not levels). Default: the folders under each source root.
        #[arg(long)]
        depth: Option<usize>,
    },
    /// Bring bundles an earlier Anvil wrote to the OKF reference format: regenerated `index.md` files,
    /// bold-kind log entries, top-level body sections, code paths as `sources`.
    Upgrade {
        #[arg(long)]
        project: Option<String>,
    },
    /// Show or set the language of the docs text Anvil writes (`en`, `es`): headings, hints, default
    /// descriptions, log messages. Without `--global` it is this repository's setting.
    Language {
        /// `en` or `es`; omit to print the effective language and where it is set.
        language: Option<String>,
        /// Set the default of every repository (`~/.anvil/config.json`) instead.
        #[arg(long)]
        global: bool,
    },
    /// List concepts with status, trust tier, and drift.
    List {
        #[arg(long)]
        json: bool,
    },
    /// Validate every bundle; stale concepts are warnings (errors with `--strict`).
    Check {
        /// Treat stale concepts as failures.
        #[arg(long)]
        strict: bool,
        #[arg(long)]
        json: bool,
    },
    /// After updating a doc: regenerate the outline block, restamp `generated` and the synced commit, log it.
    Refresh {
        /// Concept ids (`<project>/<module>`).
        ids: Vec<String>,
        /// Refresh every stale concept.
        #[arg(long, conflicts_with = "ids")]
        stale: bool,
    },
    /// Record a human review of a concept (only a person runs this).
    Verify {
        id: String,
        /// Reviewer name (default: `git config user.name`).
        #[arg(long)]
        by: Option<String>,
    },
    /// Search the concepts (BM25 over title, description, tags, headings, and body).
    Search {
        query: String,
        #[arg(long, default_value_t = 10)]
        limit: usize,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum PrereqsSubcmd {
    /// Print what the project files say a machine needs; `--write` stores it in `.harness/config.json`.
    Detect {
        /// Store the detected set under `prerequisites.detected` (your overrides are kept).
        #[arg(long)]
        write: bool,
    },
    /// Check this machine; exits 1 when a required tool is missing or at the wrong version.
    Check {
        /// Print the full report as JSON.
        #[arg(long)]
        json: bool,
        /// Check only this subrepo (plus the workspace-level tools).
        #[arg(long)]
        subrepo: Option<String>,
    },
    /// Write `init.sh` and `init.ps1`, thin wrappers around `anvil prereqs check`.
    Script {
        /// Directory to write them to (default: the repository root).
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

#[derive(Debug, Subcommand)]
pub enum ArchitectureSubcmd {
    /// Print the configured style per repo/subrepo, the rules generated from it, and the agent guidance.
    Show {
        /// Print the full report as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Record the architecture style (`none`, `hexagonal`, `clean`, `layered`, `feature-sliced`, `modular-monolith`, `event-driven`).
    Set {
        /// Style to record.
        style: String,
        /// Record it for this subrepo instead of the repository root.
        #[arg(long)]
        subrepo: Option<String>,
        /// Directory the rules are anchored to, relative to the repo or subrepo (default `src`).
        #[arg(long)]
        source_root: Option<String>,
    },
    /// Suggest a style from the folder names under each source root (changes nothing).
    Detect,
    /// Check the whole repository against the generated rules; exits 1 on any violation.
    Check {
        /// Print the full report as JSON.
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum PromptSubcmd {
    /// Print a rough request as a structured prompt: goal, context, constraints, acceptance criteria, verification, open questions.
    Improve {
        /// The request; reads stdin when missing or `-`.
        text: Option<String>,
        /// Print the same content as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Show or set, for every project of this user, what the prompt hook adds to each prompt:
    /// `off`, `memory` (default: matching memories), `context`, or `coach`. Stored in
    /// `~/.anvil/config.json`.
    Assist {
        /// New mode; shows the current one when omitted.
        #[arg(value_parser = ["off", "memory", "context", "coach"])]
        mode: Option<String>,
        /// Cap for the whole injected block, in tokens (about four characters each).
        #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
        max_tokens: Option<u32>,
        /// Prompts with fewer words are left alone.
        #[arg(long)]
        min_words: Option<u32>,
    },
}

#[derive(Debug, Subcommand)]
pub enum DbSubcmd {
    /// Write `.harness/db/tools.yaml` (source plus the read-only `anvil_select` tool) for Toolbox.
    Init {
        /// Database engine; detected from the project's .env files and dependencies when omitted.
        #[arg(long, value_parser = ["sqlite", "postgres", "mysql"])]
        kind: Option<String>,
        /// SQLite file (relative to the repository root) or server database name.
        #[arg(long)]
        database: Option<String>,
        /// Name of the Toolbox source.
        #[arg(long, default_value = "app-db")]
        name: String,
        /// Toolbox binary: a name on `PATH` or a path relative to the repository root.
        #[arg(long)]
        toolbox: Option<String>,
        /// Overwrite an existing tools file.
        #[arg(long)]
        force: bool,
    },
    /// Check the Toolbox binary, the tools file, literal passwords, and `SELECT 1`; exits 1 on a failure.
    Check,
    /// Run Toolbox as an MCP server on stdio with the project's connection (what `anvil-db` starts).
    Serve,
    /// Run one read-only SELECT through Toolbox and print the rows as JSON.
    Query {
        /// A single `SELECT` (or `WITH ... SELECT`) statement.
        sql: String,
    },
    /// Register (`on`) or remove (`off`) the `anvil-db` MCP server in every adapter.
    Mcp {
        #[arg(value_parser = ["on", "off"])]
        state: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum AgySubcmd {
    /// List the Antigravity (`agy`) model families an executor can use, with their efforts; Claude,
    /// GPT-OSS and agy's own `gemini-pro-orchestrator` models are left out.
    Models {
        #[arg(long)]
        json: bool,
        /// Ask `agy` again instead of using the cached list (kept for a day).
        #[arg(long)]
        refresh: bool,
    },
    /// Hand a brief (standard input, or `--brief`) to an agy model in this repository and report
    /// what it changed against the brief's `SCOPE:` line.
    Run {
        /// The model: `agy:<id>` or the bare id from `anvil agy models`.
        #[arg(long)]
        model: String,
        /// Effort of a model family (low, medium, high, xhigh, max): runs `<id>-<effort>` when
        /// `agy` lists it, else `<id>` as given.
        #[arg(long)]
        effort: Option<String>,
        #[arg(long)]
        brief: Option<String>,
        /// Continue an earlier run (its `conversation_id`), for follow-up instructions.
        #[arg(long)]
        conversation: Option<String>,
        /// agy permission mode: auto, accept-edits, or plan.
        #[arg(long, default_value = "auto")]
        mode: String,
        /// Seconds the run may take.
        #[arg(long, default_value_t = 540)]
        timeout: u64,
        /// Run in the background and print a job id for `anvil agy result`.
        #[arg(long)]
        detach: bool,
        #[arg(long)]
        json: bool,
        #[arg(long, hide = true)]
        job: Option<String>,
    },
    /// Show a detached run's report, waiting up to `--wait` seconds for it to finish.
    Result {
        job: String,
        #[arg(long, default_value_t = 0)]
        wait: u64,
        #[arg(long)]
        json: bool,
    },
}

/// `anvil update`: install the latest GitHub release in place of this binary.
#[derive(Debug, clap::Args)]
pub struct UpdateArgs {
    /// Only report whether a newer release exists.
    #[arg(long, conflicts_with = "mode")]
    pub check: bool,
    /// What new sessions do about newer releases, for every project of this user: `auto`
    /// (default: install in the background once a day), `notify` (only say so), or `off`.
    #[arg(long, value_parser = ["auto", "notify", "off"])]
    pub mode: Option<String>,
    /// The daily check a session starts in the background.
    #[arg(long, hide = true, conflicts_with_all = ["check", "mode"])]
    pub background: bool,
}

/// `anvil issue`: defects of Anvil itself, reported by agents and filed as GitHub issues.
#[derive(Debug, Subcommand)]
pub enum IssueSubcmd {
    /// Queue a report about Anvil misbehaving (sanitized: no paths, project names or secrets).
    Report {
        /// `false_positive`, `wrong_block`, `bug`, `crash`, or `docs`.
        #[arg(long, default_value = "bug")]
        kind: String,
        /// The part of Anvil at fault: a rule id (`root-hygiene`), a command, a hook.
        #[arg(long)]
        component: String,
        #[arg(long)]
        title: String,
        /// What happened, with the exact message.
        #[arg(long)]
        what_happened: String,
        #[arg(long)]
        expected: Option<String>,
        /// One reproduction step per flag, in order.
        #[arg(long = "step")]
        steps: Vec<String>,
        /// The exact output that shows the defect.
        #[arg(long)]
        evidence: Option<String>,
    },
    /// List queued and filed reports.
    List,
    /// File the queued reports on GitHub with the signed-in `gh` account.
    Send {
        /// Print what would be filed, file nothing.
        #[arg(long)]
        dry_run: bool,
        /// The run a turn's end starts (quiet when another one is sending).
        #[arg(long, hide = true)]
        background: bool,
    },
    /// Show or set, for every project of this user, what happens to reports: `auto` (filed when
    /// the turn ends, default), `confirm` (wait for `anvil issue send`), or `off`.
    Mode {
        #[arg(value_parser = ["auto", "confirm", "off"])]
        mode: Option<String>,
    },
}
