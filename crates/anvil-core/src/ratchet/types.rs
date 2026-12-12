//! Data types for governed ratchet candidates, evaluations, and promoted rules.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::traits::Severity;

/// Input payload when logging a new recurring agent mistake for ratchet review.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CandidateInput {
    pub rule_name: String,
    pub description: String,
    pub pattern: String,
    pub languages: Vec<String>,
    pub high_impact: bool,
    pub deterministic: bool,
    pub estimated_runtime_ms: u64,
    pub example: Option<String>,
}

/// Optional glob targeting, severity, and matching mode overrides when logging a ratchet candidate.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CandidateOptions {
    /// How to fix code the rule flags, shown with each finding so the agent can act on it.
    pub fix: Option<String>,
    pub file_globs: Vec<String>,
    pub severity: Option<Severity>,
    pub multiline: bool,
    pub match_comments_and_strings: bool,
}

/// Candidate rule stored in `.harness/candidates/<id>.json` before promotion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RatchetCandidate {
    pub id: String,
    pub rule_name: String,
    pub description: String,
    #[serde(default)]
    pub pattern: Option<String>,
    pub languages: Vec<String>,
    #[serde(default)]
    pub file_globs: Vec<String>,
    #[serde(default)]
    pub severity: Option<Severity>,
    #[serde(default)]
    pub multiline: bool,
    #[serde(default)]
    pub match_comments_and_strings: bool,
    /// How to fix code the rule flags.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix: Option<String>,
    pub recurrence: u32,
    pub high_impact: bool,
    pub deterministic: bool,
    pub estimated_runtime_ms: u64,
    pub fp_checked: bool,
    pub false_positives_found: usize,
    pub examples: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Alias for [`RatchetCandidate`].
pub type RuleCandidate = RatchetCandidate;

/// Result of evaluating a candidate against the 3 mandatory ratchet filters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RatchetEvaluation {
    pub id: String,
    pub eligible: bool,
    pub filter_recurrence_or_impact: bool,
    pub filter_deterministic_fast: bool,
    pub filter_zero_false_positives: bool,
    pub measured_runtime_ms: u64,
    pub reasons: Vec<String>,
}

/// Graduated deterministic rule stored in `.harness/rules/<id>.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromotedRule {
    pub id: String,
    pub rule_name: String,
    pub description: String,
    #[serde(default)]
    pub pattern: Option<String>,
    pub languages: Vec<String>,
    #[serde(default)]
    pub file_globs: Vec<String>,
    #[serde(default)]
    pub severity: Option<Severity>,
    #[serde(default)]
    pub multiline: bool,
    #[serde(default)]
    pub match_comments_and_strings: bool,
    /// How to fix code the rule flags; part of every finding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix: Option<String>,
    pub recurrence_at_promotion: u32,
    pub promoted_at: DateTime<Utc>,
    /// The mistake the rule compensates for (the first example seen), so a later review can tell
    /// whether agents still make it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// When a person should decide again whether the rule still earns its place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_after: Option<DateTime<Utc>>,
}
