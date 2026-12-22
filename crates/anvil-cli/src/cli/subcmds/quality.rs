//! Subcommands for the security guard, QA, context packs, the daemon, orchestrator mode, and reviews.

use super::*;

#[derive(Debug, Subcommand)]
pub enum GuardSubcmd {
    /// Show the decision per category and the custom patterns (invalid regexes are marked).
    List,
    /// Set the decision of a category (`git`, `filesystem`, `disk`, `database`, `cloud`, `infra`,
    /// `containers`, `secrets`, `opaque`, `outbound`) to `ask`, `deny`, or `allow`.
    Set { category: String, decision: String },
    /// Add a regex that resolves matching commands to `ask`, `deny`, or `allow`.
    Add {
        decision: String,
        #[arg(allow_hyphen_values = true)]
        pattern: String,
    },
    /// Remove a regex from every pattern list.
    Remove {
        #[arg(allow_hyphen_values = true)]
        pattern: String,
    },
    /// Restore the default decisions and drop every custom pattern.
    Reset,
    /// Print the decision, category, and reason for a command without running it.
    Test {
        #[arg(allow_hyphen_values = true)]
        command: String,
        /// Tool name the command would arrive from (`Bash`, `mcp__aws__call_aws`, `Read`, ...).
        #[arg(long)]
        tool: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum QaSubcmd {
    /// Detect UI platform and display onboarding driver options.
    Onboard,
    /// Persist selected web QA driver (`chrome_dev_tools`, `playwright`, `browser`, `skip`).
    SelectWeb { driver: String },
    /// Persist selected mobile QA driver (`adb_mobile_mcp`, `roborazzi`, `maestro`, `skip`).
    SelectMobile { driver: String },
    /// Evaluate raw `dom_audit.js` JSON into a compressed QA report.
    EvalWeb {
        #[arg(long)]
        dom_json: PathBuf,
        #[arg(long, default_value = "desktop")]
        viewport: String,
        #[arg(long, default_value_t = 1440)]
        width: u32,
        #[arg(long, default_value_t = 900)]
        height: u32,
        #[arg(long, value_delimiter = ',')]
        console_errors: Vec<String>,
        #[arg(long, value_delimiter = ',')]
        page_errors: Vec<String>,
    },
    /// Run headless Playwright on a URL (DOM audit), or scripted flows with `--flow`/`--all-flows`.
    Run {
        /// Page to audit; defaults to `qa.web.url`.
        url: Option<String>,
        /// Run one flow (file name or `name` of a file in `qa.web.flows_dir`).
        #[arg(long, conflicts_with = "all_flows")]
        flow: Option<String>,
        /// Run every flow in `qa.web.flows_dir`.
        #[arg(long)]
        all_flows: bool,
        /// Start the app (`qa.web.start_command`) first and stop it afterwards.
        #[arg(long)]
        start: bool,
        /// Print the full structured report as JSON.
        #[arg(long)]
        json: bool,
        /// Screenshot capture phase of the DOM audit (`before` or `after`).
        #[arg(long, default_value = "after", value_parser = ["before", "after"])]
        phase: String,
        #[arg(long, default_value = ".harness/.state/qa")]
        out_dir: PathBuf,
    },
    /// Run flows and store their screenshots as visual baselines (`.harness/qa/baseline/`).
    Baseline {
        /// Only this flow (default: every flow).
        #[arg(long)]
        flow: Option<String>,
        /// Start the app (`qa.web.start_command`) first and stop it afterwards.
        #[arg(long)]
        start: bool,
        /// Print the full structured report as JSON.
        #[arg(long)]
        json: bool,
    },
    /// List the flows in `qa.web.flows_dir` and validate them.
    Flows,
    /// Run API scenarios (HTTP calls to the backend, then database checks through Toolbox).
    Api {
        /// Scenarios to run (file name or `name`); every scenario in `qa.api.scenarios_dir` when omitted.
        names: Vec<String>,
        /// Start the API (`qa.api.start_command`) when it does not answer and stop it afterwards.
        #[arg(long)]
        start: bool,
        /// List and validate the scenarios without running them.
        #[arg(long)]
        list: bool,
        /// Print the full structured report as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Scan Android `uiautomator` XML, `logcat`, and Roborazzi diffs.
    ScanMobile {
        #[arg(long)]
        xml: Option<PathBuf>,
        #[arg(long)]
        logcat: Option<PathBuf>,
        #[arg(long, default_value_t = 1080)]
        width: i32,
        #[arg(long, default_value_t = 2400)]
        height: i32,
    },
}

#[derive(Debug, Subcommand)]
pub enum ContextSubcmd {
    /// Build a compact minimal context packet from `anvil-graph` and `anvil-memory`.
    Pack {
        #[arg(required = true)]
        targets: Vec<String>,
        #[arg(long, default_value_t = 1200)]
        max_tokens: usize,
    },
}

#[derive(Debug, Subcommand)]
pub enum DaemonSubcmd {
    /// Start the resident local `anvil-graph` daemon.
    Start {
        /// Run in the background (default).
        #[arg(long)]
        background: bool,
        /// Internal blocking foreground server mode.
        #[arg(long, hide = true)]
        foreground: bool,
    },
    /// Stop the running daemon for this repository.
    Stop,
    /// Show current daemon status, PID, port, and loaded graph counts.
    Status,
}

#[derive(Debug, Subcommand)]
pub enum SafeModeSubcmd {
    /// Show whether safe mode is on (the guard asks before risky commands) or off.
    Status {
        /// Print machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
    /// Ask before risky commands again (the default).
    On,
    /// Let Anvil work without asking; denied commands, secret files and guard changes still need you.
    Off,
}

#[derive(Debug, Subcommand)]
pub enum BriefSubcmd {
    /// Show whether brief replies are on for this user.
    Status {
        /// Print machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
    /// The agent answers first and skips preamble, recaps and closers, in every project.
    On,
    /// The agent replies at its normal length again (the default).
    Off,
}

#[derive(Debug, Subcommand)]
pub enum EvalSubcmd {
    /// Run the built-in and project cases and measure the injected context against the baseline.
    Run {
        /// Save this run's footprint as the new baseline (`.harness/evals/baseline.json`).
        #[arg(long)]
        update_baseline: bool,
        /// Print the report as JSON.
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum LoopSubcmd {
    /// Write `.harness/loops/<NAME>.json`: the goal, the agent, the stop condition and budgets.
    Init {
        name: String,
        /// What the agent works toward, in plain words.
        #[arg(long)]
        goal: String,
        /// Shell command that exits 0 once the goal is met (for example `cargo test -p api`).
        #[arg(long)]
        done_when: String,
        /// Agent to run: `claude` or `codex` (edit the spec for another command line).
        #[arg(long, default_value = "claude")]
        agent: String,
        /// Independent check that must also pass (for example `anvil check`).
        #[arg(long)]
        verifier: Option<String>,
        #[arg(long, default_value_t = 5)]
        max_iterations: u32,
        #[arg(long, default_value_t = 60)]
        max_minutes: u64,
        /// Spend limit in USD (read from the agent's JSON output).
        #[arg(long)]
        max_cost: Option<f64>,
    },
    /// Run the loop until its stop condition passes or a limit is reached (a halt exits 2).
    Run { name: String },
    /// Kill switch: stop the running loop and its agent at the next check.
    Stop { name: String },
    /// Show the iterations and report of the loop's last run.
    Status { name: String },
    /// List the loops defined in this repository.
    List,
}

#[derive(Debug, Subcommand)]
pub enum CanarySubcmd {
    /// Write the bait, a file Git ignores that looks like a forgotten copy of production secrets.
    Plant {
        /// Where to write it (default `.env.backup`); an existing file is never overwritten.
        #[arg(long)]
        file: Option<String>,
    },
    /// Show where it is planted and when it turned up in a call or a result.
    Status,
    /// Take it away. Only the user may: it is one of the guard's own protections.
    Remove,
}

#[derive(Debug, Subcommand)]
pub enum PinSubcmd {
    /// Pin a constraint for this repository (for example "do not touch the billing module").
    Add {
        /// The constraint, in the person's words.
        #[arg(required = true, num_args = 1..)]
        text: Vec<String>,
    },
    /// List the pins, numbered.
    List,
    /// Remove pin `N`, or every pin with `--all`.
    Remove {
        #[arg(required_unless_present = "all")]
        n: Option<usize>,
        #[arg(long)]
        all: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum OrchestratorSubcmd {
    /// Choose both models and efforts (interactive without flags) and generate the agents.
    Setup {
        /// Orchestrator model: `fable`, `opus`, `sonnet`, `haiku`, `inherit`, or a full `claude-*` ID.
        #[arg(long)]
        model: Option<String>,
        /// Orchestrator effort: `low`, `medium`, `high`, `xhigh`, or `max`.
        #[arg(long)]
        effort: Option<String>,
        /// Executor model (same values as `--model`).
        #[arg(long)]
        executor_model: Option<String>,
        /// Executor effort (same values as `--effort`).
        #[arg(long)]
        executor_effort: Option<String>,
    },
    /// Show the configured pair and whether the mode is on.
    Status {
        /// Print machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
    /// Enforce the roles: the orchestrator only judges and executors write within scope.
    On {
        /// Also start new Claude Code sessions in this repository as the orchestrator agent.
        #[arg(long)]
        default_agent: bool,
    },
    /// Stop enforcing the roles and stop starting sessions as the orchestrator.
    Off,
    /// Choose which MCP servers executors load (a checklist without flags).
    Tools {
        /// Servers to add: a name such as `postgres`, or a full `mcp__<server>__*` entry.
        #[arg(long, value_delimiter = ',')]
        add: Vec<String>,
        /// Servers to remove (same forms as `--add`).
        #[arg(long, value_delimiter = ',')]
        remove: Vec<String>,
        /// Only list the configured servers and which ones executors load.
        #[arg(long)]
        list: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum ReviewSubcmd {
    /// Record a real problem found in review of work that had already passed `anvil check`.
    Log {
        /// What was wrong, in one sentence.
        description: String,
        /// Kebab-case category slug, for example `error-handling` or `dead-code`.
        #[arg(long)]
        category: String,
        /// How serious the problem is.
        #[arg(long, default_value = "medium", value_parser = ["high", "medium", "low"])]
        severity: String,
        /// Where it is, as `path` or `path:line`.
        #[arg(long)]
        file: Option<String>,
        /// Who found it.
        #[arg(long, default_value = "orchestrator", value_parser = ["orchestrator", "human", "ci", "tool"])]
        source: String,
    },
    /// List recorded findings, oldest first.
    List {
        /// Only findings from the last N days.
        #[arg(long)]
        since: Option<u32>,
    },
    /// Print a compact review of a task's change and remember it for approval.
    Packet {
        /// Task to review; defaults to the active task.
        task_id: Option<String>,
    },
    /// Approve a task's reviewed change; refused if its files changed after the packet.
    Approve {
        /// Task whose packet was reviewed.
        task_id: String,
        /// What you verified, in one sentence.
        summary: String,
    },
}
