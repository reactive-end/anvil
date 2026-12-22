//! Subcommands for the code graph, memory, tasks, the ratchet, and the circuit breaker.

use super::*;

#[derive(Debug, Subcommand)]
pub enum GraphSubcmd {
    /// Full repository code graph build.
    Build {
        /// Also export NetworkX JSON to `.harness/.state/graph.json`.
        #[arg(long)]
        json: bool,
        /// Optional path to export static HTML visualization.
        #[arg(long)]
        html: Option<PathBuf>,
        /// Optional `graphify-out/graph.json` semantic overlay path.
        #[arg(long)]
        overlay: Option<PathBuf>,
    },
    /// Incremental graph update via `blake3` hashes.
    Update,
    /// Read only the AST line span of a symbol (plus optional imports).
    ReadSymbol {
        symbol: String,
        /// Omit file-level import lines from output.
        #[arg(long)]
        no_imports: bool,
    },
    /// Print compact signature-only outline for a file, directory, or repository.
    Outline {
        /// Optional repo-relative file or directory prefix.
        target: Option<String>,
        #[arg(long, default_value_t = 1500)]
        max_tokens: usize,
    },
    /// BM25/token-scored symbol and file search.
    Query {
        term: String,
        #[arg(long, default_value_t = 10)]
        limit: usize,
    },
    /// Shortest directed dependency path between two nodes.
    Path { from: String, to: String },
    /// Explain neighbors, community, and god-node status for a node.
    Explain { target: String },
    /// Generate compact Markdown architecture report.
    Report {
        #[arg(long)]
        html: Option<PathBuf>,
    },
    /// Merge multiple sub-repository graphs into a unified multi-repo graph.
    Merge {
        /// Sub-repository directories (defaults to configured `subrepos`).
        dirs: Vec<PathBuf>,
        /// Optional output path for merged binary graph.
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

/// Arguments of `anvil mem save`.
#[derive(Debug, clap::Args)]
pub struct MemSaveArgs {
    #[arg(long)]
    pub kind: String,
    #[arg(long)]
    pub title: String,
    #[arg(long)]
    pub what: String,
    #[arg(long)]
    pub why: String,
    #[arg(long = "where", visible_alias = "location")]
    pub location: String,
    #[arg(long)]
    pub learned: String,
    #[arg(long)]
    pub topic_key: Option<String>,
    #[arg(long, value_delimiter = ',')]
    pub files: Vec<String>,
    #[arg(long, value_delimiter = ',')]
    pub symbols: Vec<String>,
    #[arg(long)]
    pub ttl: Option<i64>,
    /// A line of source the memory rests on, as `FILE::TEXT` (repeatable). The memory reads
    /// as stale once the text is no longer in the file.
    #[arg(long = "quote")]
    pub quotes: Vec<String>,
    /// Save to the user's global memory (`~/.anvil/memory`), seen from every repository:
    /// facts about the machine or the person, such as an installed tool and where it lives.
    #[arg(long)]
    pub global: bool,
}

#[derive(Debug, Subcommand)]
pub enum MemSubcmd {
    /// Save or upsert a persistent memory observation.
    Save(Box<MemSaveArgs>),
    /// Progressive-disclosure BM25 FTS5 search (repository and global memory).
    Search {
        query: String,
        #[arg(long)]
        kind: Option<String>,
        #[arg(long, default_value_t = 10)]
        limit: usize,
    },
    /// Chronological neighborhood around a memory ID or topic_key.
    Timeline {
        id_or_topic: String,
        #[arg(long, default_value_t = 5)]
        before: usize,
        #[arg(long, default_value_t = 5)]
        after: usize,
    },
    /// Fetch full observation details by ID or topic_key.
    Get { id: String },
    /// Load token-budgeted session startup memory context.
    Context {
        #[arg(long, default_value_t = 800)]
        max_tokens: usize,
    },
    /// Sync Git chunks from `.harness/memory/chunks/` into SQLite.
    Sync,
    /// Cross-check memory observations against `anvil-graph` freshness.
    CheckStale,
    /// List the records to look at again: the ones the code has left behind and the ones that repeat
    /// each other. Changes nothing.
    Review {
        /// List every record found instead of the first ten of each kind.
        #[arg(long)]
        all: bool,
        #[arg(long)]
        json: bool,
    },
    /// Remove expired `session` observations.
    Cleanup,
    /// Delete an observation by ID or topic_key from SQLite and the committed chunk files, leaving
    /// a tombstone so other clones drop their copy instead of bringing it back.
    Forget {
        id_or_topic: String,
        /// Why it is forgotten (wrong, outdated, leaked a secret); kept in the tombstone.
        #[arg(long, default_value = "forgotten")]
        reason: String,
        /// Forget it from the user's global memory instead of the repository's.
        #[arg(long)]
        global: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum TasksSubcmd {
    /// Start a new tracked task in `.harness/tasks/` with a clean curated engineering title.
    Start {
        #[arg(required = true)]
        request: Vec<String>,
        /// Optional subdirectory group (e.g. `voz`), creating `.harness/tasks/voz/T-001`.
        #[arg(long)]
        group: Option<String>,
        /// Optional short custom ID (e.g. `F039`); defaults to `T-001`, `T-002`, ...
        #[arg(long)]
        id: Option<String>,
        /// Command that checks the task (`cargo test -p x`), run by `anvil tasks verify <ID>`.
        #[arg(long)]
        verify: Option<String>,
        #[arg(long)]
        author: Option<String>,
    },
    /// Create and record an LLM-curated task in one step (`done` by default).
    Record {
        /// Concise 3-18 word engineering title (never raw user chat).
        title: String,
        /// Concise 1-2 sentence technical summary.
        summary: String,
        #[arg(long, default_value = "done")]
        status: String,
        /// Optional subdirectory group (e.g. `voz`), creating `.harness/tasks/voz/T-001`.
        #[arg(long)]
        group: Option<String>,
        /// Optional short custom ID (e.g. `F039`); defaults to `T-001`, `T-002`, ...
        #[arg(long)]
        id: Option<String>,
        #[arg(long, value_delimiter = ',')]
        files: Vec<String>,
        #[arg(long)]
        author: Option<String>,
    },
    /// Explicitly skip task creation for minor tweaks or non-task edits (`0` entries in `tasks.json`).
    Skip {
        #[arg(required = true)]
        reason: Vec<String>,
    },
    /// Append a progress checkpoint entry to an existing task (updates `progress.md` and `tasks.json`).
    Update {
        task_id: String,
        summary: String,
        #[arg(long, default_value = "in_progress")]
        status: String,
        /// Completed milestones so far (comma-separated).
        #[arg(long, value_delimiter = ',')]
        done: Vec<String>,
        /// Remaining next steps for seamless recovery after interruption (comma-separated).
        #[arg(long, value_delimiter = ',')]
        next: Vec<String>,
        /// Optional blocker preventing completion.
        #[arg(long)]
        blocker: Option<String>,
        /// Optional test/check verification note.
        #[arg(long)]
        evidence: Option<String>,
        /// Command `anvil tasks verify <ID>` runs to check the task (for example `cargo test -p x`).
        #[arg(long)]
        verify: Option<String>,
        #[arg(long, value_delimiter = ',')]
        files: Vec<String>,
        #[arg(long)]
        author: Option<String>,
    },
    /// Mark a task as done with a final verified summary entry.
    Done {
        task_id: String,
        summary: String,
        /// Optional test/verification evidence attached to completion.
        #[arg(long)]
        evidence: Option<String>,
        #[arg(long, value_delimiter = ',')]
        files: Vec<String>,
        #[arg(long)]
        author: Option<String>,
    },
    /// Print the compact crash-recovery brief for an interrupted/in-progress task (or explicit ID).
    Resume {
        /// Optional task ID (`T-001` or `voz/F001`); defaults to active `in_progress` task.
        task_id: Option<String>,
    },
    /// Write an isolated per-author `plan-<user>.md` for a task.
    Plan {
        task_id: String,
        /// Markdown text or path to a `.md` file.
        markdown_or_file: String,
        #[arg(long)]
        author: Option<String>,
    },
    /// Import a `feature_list.json` / tasks JSON into conflict-free `.harness/tasks/` folders.
    Import {
        /// Optional path to the JSON file; omit to open the native OS / TUI file browser.
        file: Option<PathBuf>,
        /// Store imported tasks under `.harness/tasks/<group>/` (asks interactively if omitted).
        #[arg(long, conflicts_with = "flat")]
        group: Option<String>,
        /// Store imported tasks directly in `.harness/tasks/` without a subdirectory prompt.
        #[arg(long, conflicts_with = "group")]
        flat: bool,
        /// Use the in-terminal arrow-key TUI file browser instead of the native OS file dialog.
        #[arg(long)]
        tui: bool,
        /// Overwrite existing task metadata and append imported status entries for existing IDs.
        #[arg(long)]
        force: bool,
        #[arg(long)]
        author: Option<String>,
    },
    /// Export `.harness/tasks/` back to a single-file `feature_list.json` snapshot.
    Export {
        /// Optional destination JSON file path (prints to stdout when omitted).
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Filter exported tasks by subdirectory group name (e.g. `voz`).
        #[arg(long)]
        group: Option<String>,
        #[arg(long)]
        project: Option<String>,
    },
    /// Execute a task/feature's `verify` command and optionally record the result as evidence.
    Verify {
        task_id: String,
        /// Append the compressed result as an immutable evidence entry in `.harness/tasks/<id>/`.
        #[arg(long)]
        record: bool,
    },
    /// Rename legacy `T-YYYYMMDD-<ULID>` folders to short sequential codes (`T-001`, `T-002`, ...).
    MigrateIds,
    /// Deterministically rebuild root `tasks.json`.
    Build,
    /// List tasks in `.harness/tasks/` (optionally filtered by group or status).
    List {
        #[arg(long)]
        group: Option<String>,
        #[arg(long)]
        status: Option<String>,
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
    /// Git custom merge driver for conflict-free `tasks.json` resolution.
    MergeDriver { base: PathBuf, current: PathBuf, other: PathBuf },
}

#[derive(Debug, Subcommand)]
pub enum RatchetSubcmd {
    /// Log a recurring mistake candidate to `.harness/candidates/`.
    Log {
        #[arg(long)]
        rule: String,
        #[arg(long)]
        description: String,
        #[arg(long)]
        pattern: String,
        #[arg(long, value_delimiter = ',')]
        lang: Vec<String>,
        #[arg(long, value_delimiter = ',')]
        glob: Vec<String>,
        #[arg(long)]
        severity: Option<String>,
        #[arg(long)]
        high_impact: bool,
        #[arg(long, default_value_t = 10)]
        runtime_ms: u64,
        #[arg(long)]
        example: Option<String>,
        /// How to fix code the rule flags; shown with every finding.
        #[arg(long)]
        fix: Option<String>,
    },
    /// List pending candidates and promoted rules.
    List,
    /// Evaluate candidate against the triple ratchet filter.
    Review {
        id: String,
        /// Optional clean code sample strings or file paths to scan for false positives.
        #[arg(long)]
        samples: Vec<String>,
    },
    /// Test a candidate regex across matching repository files and measure runtime.
    Test { id: String },
    /// Promote an eligible candidate into `.harness/rules/`.
    Promote {
        id: String,
        #[arg(long)]
        severity: Option<String>,
    },
    /// List promoted rules due for review, with their hits, and propose retiring the ones that never fired.
    Audit {
        /// Print the audit as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Retire a promoted rule (moved to `.harness/rules/retired/` with the reason); a person's decision.
    Retire {
        id: String,
        /// Why the rule is no longer needed.
        #[arg(long)]
        reason: String,
    },
    /// Keep a promoted rule after reviewing it and set its next review date.
    Renew {
        id: String,
        /// Days until the next review.
        #[arg(long, default_value_t = 180)]
        days: i64,
    },
}

#[derive(Debug, Subcommand)]
pub enum CircuitSubcmd {
    /// Show current Circuit Breaker state.
    Status,
    /// Reset an OPEN Circuit Breaker back to CLOSED.
    Reset,
}
