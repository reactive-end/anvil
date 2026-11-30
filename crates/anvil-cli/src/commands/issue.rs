//! `anvil issue`: defects of Anvil itself that agents report (`report`, MCP `issue_report`),
//! filed as GitHub issues by `send`, automatically when a turn ends in `auto` mode.

mod gh;

use std::fs::OpenOptions;
use std::path::Path;

use anvil_core::config::AnvilConfig;
use anvil_core::config::issues::IssueMode;
use anvil_core::issue_report::{self, IssueDraft, IssueStore};
use anvil_core::user_config::UserConfig;
use anyhow::{Context, Result};

use crate::cli::subcmds::IssueSubcmd;

/// Any value stops the automatic filing for this process and what it starts.
const NO_ISSUES_ENV: &str = "ANVIL_NO_ISSUES";

/// Executes `anvil issue <subcommand>`.
pub fn execute(root: &Path, sub: IssueSubcmd) -> Result<()> {
    match sub {
        IssueSubcmd::Report {
            kind,
            component,
            title,
            what_happened,
            expected,
            steps,
            evidence,
        } => {
            let draft = IssueDraft {
                kind: Some(kind.parse()?),
                component,
                title,
                what_happened,
                expected: expected.unwrap_or_default(),
                steps,
                evidence,
            };
            let outcome = issue_report::report(
                &draft,
                Some(root),
                project_stacks(root),
                anvil_memory::redactor::redact_text,
            )?;
            println!("{}", issue_report::outcome_message(outcome.as_ref()));
            Ok(())
        }
        IssueSubcmd::List => list(),
        IssueSubcmd::Send { dry_run, background } => send(dry_run, background),
        IssueSubcmd::Mode { mode } => set_mode(mode.as_deref()),
    }
}

/// The stacks of the repository, by name: the only project detail a report carries.
pub fn project_stacks(root: &Path) -> Vec<String> {
    AnvilConfig::load_or_default(root)
        .map(|cfg| {
            cfg.stacks
                .iter()
                .filter_map(|s| serde_json::to_value(s).ok()?.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn list() -> Result<()> {
    let store = IssueStore::user()?;
    let pending = store.pending();
    println!("pending ({}):", pending.len());
    for issue in &pending {
        let error =
            issue.last_error.as_deref().map(|e| format!(" (last try: {e})")).unwrap_or_default();
        println!("  {} [{}] {}{error}", issue.fingerprint, issue.component, issue.title);
    }
    let sent = store.sent();
    println!("filed ({}):", sent.len());
    for issue in sent.iter().take(20) {
        println!("  {} {} {}", issue.fingerprint, issue.url.as_deref().unwrap_or("-"), issue.title);
    }
    Ok(())
}

fn set_mode(mode: Option<&str>) -> Result<()> {
    let mut cfg = UserConfig::load()?;
    if let Some(mode) = mode {
        cfg.issues.mode = mode.parse()?;
        cfg.save()?;
    }
    println!("issue reports: {} (filed on {})", cfg.issues.mode.as_str(), cfg.issues.repo());
    Ok(())
}

/// Files every pending report, at most `max_per_day` in 24 hours, one sender at a time.
fn send(dry_run: bool, background: bool) -> Result<()> {
    let store = IssueStore::user()?;
    let config = UserConfig::load().unwrap_or_default().issues;
    std::fs::create_dir_all(store.dir())?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(store.dir().join("send.lock"))
        .context("cannot open the issue send lock")?;
    if lock.try_lock().is_err() {
        if !background {
            println!("another `anvil issue send` is running");
        }
        return Ok(());
    }
    let pending = store.pending();
    let budget = (config.max_per_day as usize).saturating_sub(store.filed_last_day());
    if pending.is_empty() {
        println!("no pending issue reports");
        return Ok(());
    }
    for (index, issue) in pending.iter().enumerate() {
        if index >= budget {
            println!("daily limit of {} reached; the rest wait", config.max_per_day);
            break;
        }
        if dry_run {
            println!(
                "would file on {}: {}\n{}",
                config.repo(),
                issue_report::issue_title(issue),
                issue_report::render_body(issue)
            );
            continue;
        }
        match gh::file(config.repo(), issue) {
            Ok(filed) => {
                store.mark_sent(issue, filed.url())?;
                let verb =
                    if matches!(filed, gh::Filed::Created(_)) { "filed" } else { "commented on" };
                println!("{verb} {}", filed.url());
            }
            Err(err) => {
                store.mark_failed(issue, &format!("{err:#}"))?;
                println!("could not file {}: {err:#}", issue.fingerprint);
            }
        }
    }
    Ok(())
}

/// End of a turn: files the pending reports in the background (`auto` mode).
pub fn after_turn() {
    if std::env::var_os(NO_ISSUES_ENV).is_some() || std::env::var_os("CI").is_some() {
        return;
    }
    let config = UserConfig::load().unwrap_or_default().issues;
    let Ok(store) = IssueStore::user() else { return };
    if config.mode != IssueMode::Auto || store.pending().is_empty() {
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        let _ =
            crate::commands::background::spawn_detached(&exe, &["issue", "send", "--background"]);
    }
}

/// What a new session should hear: issues filed since the last one, reports still waiting.
pub fn session_notice() -> Option<String> {
    let store = IssueStore::user().ok()?;
    let mut lines = Vec::new();
    for issue in store.take_unannounced() {
        lines.push(format!("filed {} ({})", issue.url.as_deref().unwrap_or("-"), issue.title));
    }
    let pending = store.pending();
    let mode = UserConfig::load().unwrap_or_default().issues.mode;
    if let Some(error) = pending.iter().find_map(|i| i.last_error.as_deref()) {
        lines.push(format!("{} report(s) could not be filed: {error}", pending.len()));
    } else if !pending.is_empty() && mode == IssueMode::Confirm {
        lines.push(format!("{} report(s) wait for `anvil issue send`", pending.len()));
    }
    (!lines.is_empty())
        .then(|| format!("Anvil issue reports: {}. Tell the user.", lines.join("; ")))
}
