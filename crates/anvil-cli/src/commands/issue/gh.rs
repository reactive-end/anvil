//! Filing a report with the GitHub CLI, as whichever account `gh` is signed in with: a new issue,
//! or a comment on the open or closed issue that already carries the report id.

use std::process::{Command, Stdio};

use anvil_core::issue_report::{QueuedIssue, issue_title, render_body, render_repeat_comment};
use anyhow::{Context, Result, bail};

/// Replaces the `gh` program (a mirror, or a fake in tests).
const GH_ENV: &str = "ANVIL_GH";
/// Label added when the repository has it; filing goes on without it otherwise.
const LABEL: &str = "auto-report";

/// What filing did.
pub enum Filed {
    Created(String),
    Commented(String),
}

impl Filed {
    pub fn url(&self) -> &str {
        match self {
            Self::Created(url) | Self::Commented(url) => url,
        }
    }
}

/// Files `issue` on `repo`.
pub fn file(repo: &str, issue: &QueuedIssue) -> Result<Filed> {
    if let Some((number, url)) = existing(repo, &issue.fingerprint)? {
        let body = render_repeat_comment(issue);
        run(&["issue", "comment", &number, "--repo", repo, "--body", &body])?;
        return Ok(Filed::Commented(url));
    }
    let title = issue_title(issue);
    let body = render_body(issue);
    let create = |label: bool| {
        let mut args = vec!["issue", "create", "--repo", repo, "--title", &title, "--body", &body];
        if label {
            args.extend(["--label", LABEL]);
        }
        run(&args)
    };
    let out = match create(true) {
        Ok(out) => out,
        Err(err) if format!("{err:#}").contains("label") => create(false)?,
        Err(err) => return Err(err),
    };
    let url = out.lines().rev().find(|l| l.starts_with("https://")).unwrap_or(out.trim());
    Ok(Filed::Created(url.trim().to_owned()))
}

/// The number and URL of an issue whose body holds `fingerprint`.
fn existing(repo: &str, fingerprint: &str) -> Result<Option<(String, String)>> {
    let query = format!("\"{fingerprint}\" in:body");
    let out = run(&[
        "issue",
        "list",
        "--repo",
        repo,
        "--state",
        "all",
        "--search",
        &query,
        "--limit",
        "1",
        "--json",
        "number,url",
    ])?;
    let found: Vec<serde_json::Value> =
        serde_json::from_str(out.trim()).context("unexpected answer from `gh issue list`")?;
    Ok(found.first().and_then(|hit| {
        Some((hit.get("number")?.as_u64()?.to_string(), hit.get("url")?.as_str()?.to_owned()))
    }))
}

fn run(args: &[&str]) -> Result<String> {
    let program = std::env::var(GH_ENV).unwrap_or_else(|_| "gh".to_owned());
    let output =
        Command::new(&program).args(args).stdin(Stdio::null()).output().with_context(|| {
            format!("`{program}` did not start (install the GitHub CLI and run `gh auth login`)")
        })?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        bail!("`gh {}` failed: {}", args.first().copied().unwrap_or(""), err.trim());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
