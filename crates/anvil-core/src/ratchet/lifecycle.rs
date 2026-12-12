//! Every promoted rule carries why it exists and when to look at it again: rules compensate for
//! mistakes agents made, and agents change. `audit` lists the rules due for review and proposes
//! retiring the ones that never fired; `retire` moves a rule to `.harness/rules/retired/` with the
//! reason, so the decision stays on record.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use chrono::{DateTime, Duration, Utc};
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};

use super::{PromotedRule, list_rules, rules_dir};
use crate::fs_util::atomic_write;

/// Days after promotion before a rule is due for review.
pub const REVIEW_AFTER_DAYS: i64 = 180;

/// What `audit` proposes for a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Proposal {
    /// Not due yet.
    Keep,
    /// Due, and it caught mistakes: confirm it still earns its place and set a new date.
    Review,
    /// Due, and it never fired: the mistake may be gone.
    Retire,
}

/// One promoted rule as `audit` sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleAudit {
    pub id: String,
    pub rule_name: String,
    pub reason: Option<String>,
    pub promoted_at: DateTime<Utc>,
    pub review_after: DateTime<Utc>,
    /// Times it flagged code, from `anvil stats`.
    pub hits: u64,
    pub proposal: Proposal,
}

/// A rule taken out of force, kept with why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetiredRule {
    #[serde(flatten)]
    pub rule: PromotedRule,
    pub retired_at: DateTime<Utc>,
    pub retired_reason: String,
}

/// When `rule` is due for review: its own date, else [`REVIEW_AFTER_DAYS`] after promotion.
pub fn review_date(rule: &PromotedRule) -> DateTime<Utc> {
    rule.review_after.unwrap_or(rule.promoted_at + Duration::days(REVIEW_AFTER_DAYS))
}

/// Audits every promoted rule against `now` and the rule hits counted by `anvil stats`.
pub fn audit_rules(
    repo_root: &Path,
    hits: &FxHashMap<String, u64>,
    now: DateTime<Utc>,
) -> Result<Vec<RuleAudit>> {
    let mut audits: Vec<RuleAudit> = list_rules(repo_root)?
        .into_iter()
        .map(|rule| {
            let review_after = review_date(&rule);
            let hits = hits.get(&rule.rule_name).copied().unwrap_or(0);
            let proposal = match (review_after <= now, hits) {
                (false, _) => Proposal::Keep,
                (true, 0) => Proposal::Retire,
                (true, _) => Proposal::Review,
            };
            RuleAudit {
                id: rule.id,
                rule_name: rule.rule_name,
                reason: rule.reason,
                promoted_at: rule.promoted_at,
                review_after,
                hits,
                proposal,
            }
        })
        .collect();
    audits.sort_by_key(|a| (a.proposal == Proposal::Keep, a.review_after));
    Ok(audits)
}

/// Moves rule `id` to `.harness/rules/retired/` with `reason`; it stops being enforced.
pub fn retire_rule(repo_root: &Path, id: &str, reason: &str) -> Result<RetiredRule> {
    if reason.trim().is_empty() {
        bail!("say why the rule is retired (`--reason`)");
    }
    let path = rules_dir(repo_root).join(format!("{id}.json"));
    let raw = fs::read_to_string(&path)
        .with_context(|| format!("rule `{id}` not found at {}", path.display()))?;
    let rule: PromotedRule = serde_json::from_str(&raw)
        .with_context(|| format!("invalid JSON at {}", path.display()))?;
    let retired =
        RetiredRule { rule, retired_at: Utc::now(), retired_reason: reason.trim().to_owned() };
    let dir = rules_dir(repo_root).join("retired");
    fs::create_dir_all(&dir).with_context(|| format!("failed to create {}", dir.display()))?;
    let json = serde_json::to_string_pretty(&retired)?;
    atomic_write(&dir.join(format!("{id}.json")), format!("{json}\n").as_bytes())?;
    fs::remove_file(&path).with_context(|| format!("failed to remove {}", path.display()))?;
    Ok(retired)
}

/// Sets a new review date for rule `id` after a person confirmed it still earns its place.
pub fn renew_rule(repo_root: &Path, id: &str, days: i64) -> Result<PromotedRule> {
    let path = rules_dir(repo_root).join(format!("{id}.json"));
    let raw = fs::read_to_string(&path)
        .with_context(|| format!("rule `{id}` not found at {}", path.display()))?;
    let mut rule: PromotedRule = serde_json::from_str(&raw)
        .with_context(|| format!("invalid JSON at {}", path.display()))?;
    rule.review_after = Some(Utc::now() + Duration::days(days.max(1)));
    let json = serde_json::to_string_pretty(&rule)?;
    atomic_write(&path, format!("{json}\n").as_bytes())?;
    Ok(rule)
}
