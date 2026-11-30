//! Defects agents report about Anvil itself (a check that flags valid code, a guard that blocks
//! a legitimate step, a crash), queued in `~/.anvil/issues/` and filed as GitHub issues by
//! `anvil issue send`. Every report is sanitized before it is stored: the issue repository is
//! public.

mod render;
pub mod sanitize;

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub use render::{issue_title, render_body, render_repeat_comment};
pub use sanitize::Sanitizer;

use crate::config::issues::IssueMode;
use crate::fs_util::atomic_write;

/// What kind of defect a report describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueKind {
    /// A check or rule flags code that is fine.
    FalsePositive,
    /// A guard or gate stops a legitimate step.
    WrongBlock,
    /// Wrong result or behaviour.
    Bug,
    /// A panic, an internal error, a hang.
    Crash,
    /// Instructions or messages that mislead.
    Docs,
}

impl IssueKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FalsePositive => "false_positive",
            Self::WrongBlock => "wrong_block",
            Self::Bug => "bug",
            Self::Crash => "crash",
            Self::Docs => "docs",
        }
    }

    /// Words for the issue title prefix.
    pub fn label(self) -> &'static str {
        match self {
            Self::FalsePositive => "false positive",
            Self::WrongBlock => "wrong block",
            Self::Bug => "bug",
            Self::Crash => "crash",
            Self::Docs => "docs",
        }
    }
}

impl std::str::FromStr for IssueKind {
    type Err = anyhow::Error;

    fn from_str(text: &str) -> Result<Self> {
        match text.trim().replace('-', "_").as_str() {
            "false_positive" => Ok(Self::FalsePositive),
            "wrong_block" => Ok(Self::WrongBlock),
            "bug" => Ok(Self::Bug),
            "crash" => Ok(Self::Crash),
            "docs" => Ok(Self::Docs),
            other => bail!(
                "unknown issue kind `{other}` (false_positive, wrong_block, bug, crash, docs)"
            ),
        }
    }
}

/// What an agent reports, before it is sanitized.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IssueDraft {
    pub kind: Option<IssueKind>,
    /// The part of Anvil at fault: a rule id (`root-hygiene`), a command, a hook.
    pub component: String,
    pub title: String,
    pub what_happened: String,
    pub expected: String,
    pub steps: Vec<String>,
    /// The exact message or output, short.
    pub evidence: Option<String>,
}

/// A sanitized report, waiting in `pending/` or filed in `sent/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueuedIssue {
    pub fingerprint: String,
    pub kind: IssueKind,
    pub component: String,
    pub title: String,
    pub what_happened: String,
    pub expected: String,
    #[serde(default)]
    pub steps: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    pub anvil_version: String,
    pub os: String,
    #[serde(default)]
    pub stacks: Vec<String>,
    pub first_seen: String,
    pub occurrences: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sent_at: Option<String>,
    #[serde(default)]
    pub announced: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
}

/// What `queue` did with a draft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueueOutcome {
    /// A new report, waiting to be filed.
    Queued(QueuedIssue),
    /// The same defect was already waiting; its count went up.
    AlreadyPending(QueuedIssue),
    /// The same defect was already filed for this version.
    AlreadyFiled(QueuedIssue),
}

/// The `issues/` folder: `pending/` and `sent/`, one JSON file per fingerprint.
#[derive(Debug, Clone)]
pub struct IssueStore {
    dir: PathBuf,
}

impl IssueStore {
    /// `<ANVIL_HOME or ~/.anvil>/issues`.
    pub fn user() -> Result<Self> {
        let dir = crate::user_config::anvil_dir().context("no home directory for issue reports")?;
        Ok(Self::at(dir.join("issues")))
    }

    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// Sanitizes `draft` and queues it, unless the same defect is waiting or already filed for
    /// this version (then its count goes up, or nothing changes).
    pub fn queue(
        &self,
        draft: &IssueDraft,
        sanitizer: &Sanitizer,
        stacks: Vec<String>,
    ) -> Result<QueueOutcome> {
        let issue = prepare(draft, sanitizer, stacks)?;
        if let Some(filed) = self.read(&self.sent_path(&issue.fingerprint))
            && filed.anvil_version == issue.anvil_version
        {
            return Ok(QueueOutcome::AlreadyFiled(filed));
        }
        let pending_path = self.pending_path(&issue.fingerprint);
        if let Some(mut waiting) = self.read(&pending_path) {
            waiting.occurrences += 1;
            self.write(&pending_path, &waiting)?;
            return Ok(QueueOutcome::AlreadyPending(waiting));
        }
        self.write(&pending_path, &issue)?;
        Ok(QueueOutcome::Queued(issue))
    }

    /// Reports waiting to be filed, oldest first.
    pub fn pending(&self) -> Vec<QueuedIssue> {
        let mut out = self.read_all("pending");
        out.sort_by(|a, b| a.first_seen.cmp(&b.first_seen));
        out
    }

    /// Reports already filed, newest first.
    pub fn sent(&self) -> Vec<QueuedIssue> {
        let mut out = self.read_all("sent");
        out.sort_by(|a, b| b.sent_at.cmp(&a.sent_at));
        out
    }

    /// Moves `issue` to `sent/` with the URL it was filed (or commented) at.
    pub fn mark_sent(&self, issue: &QueuedIssue, url: &str) -> Result<()> {
        let mut filed = issue.clone();
        filed.url = Some(url.to_owned());
        filed.sent_at = Some(now());
        filed.announced = false;
        filed.last_error = None;
        self.write(&self.sent_path(&issue.fingerprint), &filed)?;
        let _ = fs::remove_file(self.pending_path(&issue.fingerprint));
        Ok(())
    }

    /// Keeps `issue` waiting with the reason it could not be filed.
    pub fn mark_failed(&self, issue: &QueuedIssue, error: &str) -> Result<()> {
        let mut waiting = issue.clone();
        waiting.last_error = Some(error.chars().take(300).collect());
        self.write(&self.pending_path(&issue.fingerprint), &waiting)
    }

    /// Issues filed in the last 24 hours.
    pub fn filed_last_day(&self) -> usize {
        let cutoff = chrono::Utc::now() - chrono::Duration::hours(24);
        self.sent()
            .iter()
            .filter_map(|i| i.sent_at.as_deref())
            .filter_map(|at| chrono::DateTime::parse_from_rfc3339(at).ok())
            .filter(|at| *at >= cutoff)
            .count()
    }

    /// Filed issues no session has been told about yet; they count as told from now on.
    pub fn take_unannounced(&self) -> Vec<QueuedIssue> {
        let mut out = Vec::new();
        for mut issue in self.sent().into_iter().filter(|i| !i.announced) {
            issue.announced = true;
            if self.write(&self.sent_path(&issue.fingerprint), &issue).is_ok() {
                out.push(issue);
            }
        }
        out
    }

    /// The folder a lock for one sender at a time lives in.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn pending_path(&self, fingerprint: &str) -> PathBuf {
        self.dir.join("pending").join(format!("{fingerprint}.json"))
    }

    fn sent_path(&self, fingerprint: &str) -> PathBuf {
        self.dir.join("sent").join(format!("{fingerprint}.json"))
    }

    fn read(&self, path: &Path) -> Option<QueuedIssue> {
        serde_json::from_str(&fs::read_to_string(path).ok()?).ok()
    }

    fn read_all(&self, sub: &str) -> Vec<QueuedIssue> {
        let Ok(entries) = fs::read_dir(self.dir.join(sub)) else {
            return Vec::new();
        };
        entries.flatten().filter_map(|entry| self.read(&entry.path())).collect()
    }

    fn write(&self, path: &Path, issue: &QueuedIssue) -> Result<()> {
        let json = serde_json::to_string_pretty(issue)?;
        atomic_write(path, format!("{json}\n").as_bytes())
    }
}

/// Queues `draft` in the user's store, sanitized for `repo_root`, unless reporting is off
/// (`None`). `secrets` removes credentials (the memory redactor).
pub fn report(
    draft: &IssueDraft,
    repo_root: Option<&Path>,
    stacks: Vec<String>,
    secrets: fn(&str) -> String,
) -> Result<Option<QueueOutcome>> {
    let config = crate::user_config::UserConfig::load().unwrap_or_default().issues;
    if config.mode == IssueMode::Off {
        return Ok(None);
    }
    let sanitizer = Sanitizer::for_repo(repo_root, Some(secrets));
    IssueStore::user()?.queue(draft, &sanitizer, stacks).map(Some)
}

/// One line telling the reporter what happens next.
pub fn outcome_message(outcome: Option<&QueueOutcome>) -> String {
    let mode = crate::user_config::UserConfig::load().unwrap_or_default().issues;
    let when = match mode.mode {
        IssueMode::Auto => format!("it is filed on {} when this turn ends", mode.repo()),
        _ => "the user files it with `anvil issue send`".to_owned(),
    };
    match outcome {
        None => "issue reporting is off (`anvil issue mode`); nothing was recorded".to_owned(),
        Some(QueueOutcome::Queued(issue)) => {
            format!("report {} queued; {when}", issue.fingerprint)
        }
        Some(QueueOutcome::AlreadyPending(issue)) => format!(
            "the same defect is already queued as {} ({} times); {when}",
            issue.fingerprint, issue.occurrences
        ),
        Some(QueueOutcome::AlreadyFiled(issue)) => format!(
            "already filed for this version: {}",
            issue.url.as_deref().unwrap_or(&issue.fingerprint)
        ),
    }
}

/// Sanitizes and validates a draft into a report with its fingerprint.
fn prepare(draft: &IssueDraft, s: &Sanitizer, stacks: Vec<String>) -> Result<QueuedIssue> {
    use sanitize::{MAX_FIELD_CHARS, MAX_TITLE_CHARS};
    let kind = draft.kind.unwrap_or(IssueKind::Bug);
    let title = s.clean(&draft.title, MAX_TITLE_CHARS);
    let what_happened = s.clean(&draft.what_happened, MAX_FIELD_CHARS);
    if title.is_empty() || what_happened.is_empty() {
        bail!("an issue report needs a title and what happened");
    }
    let component = s.clean(&draft.component, 60);
    let component = if component.is_empty() { "unknown".to_owned() } else { component };
    Ok(QueuedIssue {
        fingerprint: fingerprint(kind, &component, &title),
        kind,
        component,
        title,
        what_happened,
        expected: s.clean(&draft.expected, MAX_FIELD_CHARS),
        steps: draft
            .steps
            .iter()
            .map(|step| s.clean(step, 400))
            .filter(|step| !step.is_empty())
            .take(15)
            .collect(),
        evidence: draft
            .evidence
            .as_deref()
            .map(|e| s.clean(e, MAX_FIELD_CHARS))
            .filter(|e| !e.is_empty()),
        anvil_version: env!("CARGO_PKG_VERSION").to_owned(),
        os: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
        stacks,
        first_seen: now(),
        occurrences: 1,
        url: None,
        sent_at: None,
        announced: false,
        last_error: None,
    })
}

/// Twelve hex characters naming a defect: its kind, component, and title words. Two agents that
/// word the same title differently still file twice; the maintainer merges those.
pub fn fingerprint(kind: IssueKind, component: &str, title: &str) -> String {
    let words: Vec<String> = title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    let key = format!("{}|{}|{}", kind.as_str(), component.to_lowercase(), words.join(" "));
    let digest = Sha256::digest(key.as_bytes());
    digest.iter().take(6).map(|b| format!("{b:02x}")).collect()
}

fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

#[cfg(test)]
mod tests;
