//! Opt-in SonarQube integration: `sonar-project.properties` parsing, local Tier 0 complexity
//! check, and SonarQube Web API client (`qualitygates` & `issues`).

use std::fs;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

use anyhow::{Context, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::allow_marker;
use crate::traits::{Diagnostic, Severity};

mod complexity;

use complexity::*;

/// Parsed fields from `sonar-project.properties`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SonarProperties {
    pub project_key: Option<String>,
    pub host_url: Option<String>,
    pub sources: Option<String>,
    pub exclusions: Option<String>,
}

/// One condition evaluated by a SonarQube Quality Gate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateCondition {
    pub status: String,
    pub metric_key: String,
    pub comparator: String,
    pub error_threshold: String,
    pub actual_value: String,
}

/// Summary of `/api/qualitygates/project_status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QualityGateReport {
    pub status: String,
    pub conditions: Vec<GateCondition>,
}

/// Compact issue item returned from `/api/issues/search`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SonarIssue {
    pub key: String,
    pub rule: String,
    pub severity: String,
    pub component: String,
    pub line: u32,
    pub message: String,
}

/// Reads and parses `<dir>/sonar-project.properties` when present.
pub fn parse_sonar_properties(dir: &Path) -> Option<SonarProperties> {
    let raw = fs::read_to_string(dir.join("sonar-project.properties")).ok()?;
    let mut props = SonarProperties::default();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('!') {
            continue;
        }
        let Some((k, v)) = trimmed.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        if val.is_empty() {
            continue;
        }
        match key {
            "sonar.projectKey" => props.project_key = Some(val.to_owned()),
            "sonar.host.url" => props.host_url = Some(val.trim_end_matches('/').to_owned()),
            "sonar.sources" => props.sources = Some(val.to_owned()),
            "sonar.exclusions" => props.exclusions = Some(val.to_owned()),
            _ => {}
        }
    }
    Some(props)
}

/// Local Tier 0 approximation of Sonar S3776 cognitive complexity per function/method.
pub fn check_cognitive_complexity(
    rel_path: &str,
    source: &str,
    max_complexity: usize,
) -> Vec<Diagnostic> {
    if !is_code_file(rel_path) {
        return Vec::new();
    }
    let lines: Vec<&str> = source.lines().collect();
    let is_indent_lang = rel_path.ends_with(".py") || rel_path.ends_with(".gd");
    let is_rust = rel_path.ends_with(".rs");
    let blocks = collect_fn_blocks(&lines, is_indent_lang, is_rust);
    let mut diags = Vec::new();
    for (name, start_idx, end_idx) in blocks {
        if has_allow_comment(&lines, start_idx, "sonar:cognitive-complexity") {
            continue;
        }
        let score = score_block_complexity(&lines[start_idx..=end_idx], is_indent_lang, is_rust);
        if score > max_complexity {
            diags.push(Diagnostic {
                rule: "sonar:cognitive-complexity".to_owned(),
                severity: Severity::Error,
                file: rel_path.to_owned(),
                line: u32::try_from(start_idx + 1).unwrap_or(1),
                column: 1,
                end_line: None,
                message: format!(
                    "function `{name}` cognitive complexity {score} exceeds Sonar limit {max_complexity}"
                ),
                suggestion: Some("Extract helper functions or replace deep nesting with early returns.".to_owned()),
            });
        }
    }
    diags
}

/// Fetches Quality Gate status from a SonarQube Server/Cloud instance.
pub fn fetch_quality_gate(
    host_url: &str,
    project_key: &str,
    branch: Option<&str>,
    token: Option<&str>,
) -> Result<QualityGateReport> {
    let base = host_url.trim_end_matches('/');
    let mut url = format!(
        "{base}/api/qualitygates/project_status?projectKey={}",
        percent_encode(project_key)
    );
    if let Some(b) = branch.filter(|s| !s.is_empty()) {
        url.push_str("&branch=");
        url.push_str(&percent_encode(b));
    }
    let body = sonar_get_json(&url, token)?;
    let status = body["projectStatus"]["status"].as_str().unwrap_or("UNKNOWN").to_owned();
    let conditions = body["projectStatus"]["conditions"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|c| GateCondition {
                    status: c["status"].as_str().unwrap_or("").to_owned(),
                    metric_key: c["metricKey"].as_str().unwrap_or("").to_owned(),
                    comparator: c["comparator"].as_str().unwrap_or("").to_owned(),
                    error_threshold: c["errorThreshold"].as_str().unwrap_or("").to_owned(),
                    actual_value: c["actualValue"].as_str().unwrap_or("").to_owned(),
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(QualityGateReport { status, conditions })
}

/// Fetches unresolved New Code issues from a SonarQube Server/Cloud instance.
pub fn fetch_new_code_issues(
    host_url: &str,
    project_key: &str,
    branch: Option<&str>,
    token: Option<&str>,
    limit: usize,
) -> Result<Vec<SonarIssue>> {
    let base = host_url.trim_end_matches('/');
    let ps = limit.clamp(1, 100);
    let mut url = format!(
        "{base}/api/issues/search?componentKeys={}&resolved=false&inNewCodePeriod=true&ps={ps}",
        percent_encode(project_key)
    );
    if let Some(b) = branch.filter(|s| !s.is_empty()) {
        url.push_str("&branch=");
        url.push_str(&percent_encode(b));
    }
    let body = sonar_get_json(&url, token)?;
    let issues = body["issues"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|item| SonarIssue {
                    key: item["key"].as_str().unwrap_or("").to_owned(),
                    rule: item["rule"].as_str().unwrap_or("").to_owned(),
                    severity: item["severity"].as_str().unwrap_or("").to_owned(),
                    component: item["component"].as_str().unwrap_or("").to_owned(),
                    line: item["line"].as_u64().and_then(|v| u32::try_from(v).ok()).unwrap_or(0),
                    message: item["message"].as_str().unwrap_or("").to_owned(),
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(issues)
}

fn sonar_get_json(url: &str, token: Option<&str>) -> Result<Value> {
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(10)).build();
    let mut req = agent.get(url);
    if let Some(tok) = token.filter(|t| !t.is_empty()) {
        let encoded = base64_encode(format!("{tok}:").as_bytes());
        req = req.set("Authorization", &format!("Basic {encoded}"));
    }
    let resp = req.call().with_context(|| format!("SonarQube request failed: {url}"))?;
    let raw = resp.into_string().context("failed to read SonarQube response body")?;
    let val: Value =
        serde_json::from_str(&raw).context("failed to parse SonarQube JSON response")?;
    Ok(val)
}

/// A comment marker for `rule` on line `idx` or up to three lines above it.
pub(crate) fn has_allow_comment(lines: &[&str], idx: usize, rule: &str) -> bool {
    let start = idx.saturating_sub(3);
    lines[start..=idx].iter().any(|line| allow_marker::comment_line_allows(line, rule))
}

fn is_code_file(rel: &str) -> bool {
    const EXTS: &[&str] = &[
        ".rs", ".ts", ".tsx", ".js", ".jsx", ".mjs", ".php", ".py", ".kt", ".java", ".dart", ".gd",
        ".go", ".cs",
    ];
    let lower = rel.to_ascii_lowercase();
    EXTS.iter().any(|ext| lower.ends_with(ext))
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = *chunk.get(1).unwrap_or(&0);
        let b2 = *chunk.get(2).unwrap_or(&0);
        let n = (u32::from(b0) << 16) | (u32::from(b1) << 8) | u32::from(b2);
        out.push(char::from(TABLE[((n >> 18) & 63) as usize]));
        out.push(char::from(TABLE[((n >> 12) & 63) as usize]));
        out.push(if chunk.len() > 1 { char::from(TABLE[((n >> 6) & 63) as usize]) } else { '=' });
        out.push(if chunk.len() > 2 { char::from(TABLE[(n & 63) as usize]) } else { '=' });
    }
    out
}
