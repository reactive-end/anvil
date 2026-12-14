//! What a finished task leaves for the living docs: the concepts documenting its code that were not
//! refreshed while it ran, and the modules it changed substantially that no concept documents yet.
//!
//! Read-only: it suggests commands for the agent, it never writes a concept (prose is the agent's).

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use anvil_core::config::AnvilConfig;
use anvil_graph::builder::is_indexable;
use anvil_graph::model::CodeGraph;
use anvil_graph::store;
use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::bundle::{self, Bundle};
use crate::concept::{Concept, scan_all};
use crate::drift::documenting;
use crate::paths::PathMatcher;
use crate::scaffold::{self, ModulePlan};

/// Changed lines (added plus removed; a new file counts all its lines) from which a module the
/// task changed deserves a concept of its own.
pub const WORTH_LINES: usize = 30;

/// A module the task changed that no concept documents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NewModule {
    pub project: String,
    /// Module path inside the bundle, as `anvil docs new` takes it.
    pub module: String,
    /// Repo-relative globs for `--paths`.
    pub paths: Vec<String>,
    /// The task's files inside the module.
    pub files: Vec<String>,
    pub changed_lines: usize,
}

/// The docs work a task leaves behind.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct DocsFollowup {
    /// Keys (`project/module`) of concepts documenting changed code, not refreshed since the start.
    pub refresh: Vec<String>,
    /// Modules worth a concept.
    pub create: Vec<NewModule>,
    /// The repository has no docs bundle, and the task changed enough code to start one.
    pub no_bundle: bool,
}

impl DocsFollowup {
    pub fn is_empty(&self) -> bool {
        self.refresh.is_empty() && self.create.is_empty() && !self.no_bundle
    }

    /// One instruction per line, for the agent that closed the task.
    pub fn instructions(&self) -> Vec<String> {
        let mut out = Vec::new();
        for key in &self.refresh {
            out.push(format!(
                "Docs: `{key}` documents code this task changed and was not refreshed. If behaviour, contract, or invariants changed, update its prose; then run `anvil docs refresh {key}`."
            ));
        }
        for module in &self.create {
            let globs: Vec<String> = module.paths.iter().map(|p| format!("'{p}'")).collect();
            out.push(format!(
                "Docs: this task changed `{}` ({} file(s), {} lines) and no concept documents it. Document it now: `anvil docs new {} --project {} --paths {}`, replace every hint with real Purpose, Responsibilities, Public interface prose and Invariants, then `anvil docs refresh {}/{}` and `anvil docs check`.",
                module.module,
                module.files.len(),
                module.changed_lines,
                module.module,
                module.project,
                globs.join(" "),
                module.project,
                module.module
            ));
        }
        if self.no_bundle {
            out.push(
                "Docs: this repository has no living docs yet and this task changed enough code to start them: `anvil docs init`, then `anvil docs scaffold`, and fill the concepts of the modules this task touched (the `living-docs` skill explains how)."
                    .to_owned(),
            );
        }
        out
    }
}

/// The follow-up for a task that touched `files` (repo-relative) and started at `since`.
pub fn for_task(
    root: &Path,
    config: &AnvilConfig,
    files: &[String],
    since: Option<DateTime<Utc>>,
) -> DocsFollowup {
    let mut followup = DocsFollowup::default();
    if !config.docs.suggest_on_task_done {
        return followup;
    }
    let sources: Vec<String> = files
        .iter()
        .map(|f| f.replace('\\', "/"))
        .filter(|f| root.join(f).is_file() && is_indexable(root, f) && !is_test_path(f))
        .collect();
    if sources.is_empty() {
        return followup;
    }
    let bundles = bundle::existing(root, config);
    if bundles.is_empty() {
        followup.no_bundle = changed_lines(root, &sources) >= WORTH_LINES;
        return followup;
    }
    let concepts = scan_all(root, &bundles, false);
    let mut undocumented = Vec::new();
    for file in &sources {
        let hits = documenting(&concepts, file);
        if hits.is_empty() {
            undocumented.push(file.clone());
        }
        for concept in hits {
            let key = concept.key();
            if !refreshed_since(concept, since) && !followup.refresh.contains(&key) {
                followup.refresh.push(key);
            }
        }
    }
    if !undocumented.is_empty()
        && let Some(graph) = load_graph(root)
    {
        followup.create = new_modules(root, &graph, &bundles, &undocumented);
    }
    followup
}

fn refreshed_since(concept: &Concept, since: Option<DateTime<Utc>>) -> bool {
    let Some(since) = since else {
        return false;
    };
    concept.doc.generated().and_then(|g| g.instant()).is_some_and(|at| at >= since)
}

/// Groups the undocumented files by the module `anvil docs scaffold` would plan for them and keeps
/// the modules with a new file or at least [`WORTH_LINES`] changed lines.
fn new_modules(
    root: &Path,
    graph: &CodeGraph,
    bundles: &[Bundle],
    files: &[String],
) -> Vec<NewModule> {
    let mut grouped: BTreeMap<(String, String), (ModulePlan, Vec<String>)> = BTreeMap::new();
    for bundle in bundles {
        for plan in scaffold::plan(graph, bundle, None) {
            let globs: Vec<String> =
                std::iter::once(&plan.glob).chain(&plan.roots).cloned().collect();
            let Ok(matcher) = PathMatcher::new(&globs) else {
                continue;
            };
            let inside: Vec<String> =
                files.iter().filter(|f| matcher.is_match(f)).cloned().collect();
            if !inside.is_empty() {
                grouped
                    .entry((bundle.project.clone(), plan.module.clone()))
                    .or_insert_with(|| (plan.clone(), Vec::new()))
                    .1
                    .extend(inside);
            }
        }
    }
    grouped
        .into_iter()
        .filter_map(|((project, module), (plan, files))| {
            let changed_lines = changed_lines(root, &files);
            let has_new_file = files.iter().any(|f| is_new_file(root, f));
            (has_new_file || changed_lines >= WORTH_LINES).then(|| NewModule {
                project,
                module,
                paths: std::iter::once(plan.glob).chain(plan.roots).collect(),
                files,
                changed_lines,
            })
        })
        .collect()
}

fn load_graph(root: &Path) -> Option<CodeGraph> {
    store::load_binary(&store::default_bin_path(root)).ok()
}

/// Test code is documented by the module it tests, never on its own.
fn is_test_path(rel: &str) -> bool {
    let lower = rel.to_ascii_lowercase();
    let name = lower.rsplit('/').next().unwrap_or(&lower);
    lower.split('/').any(|seg| matches!(seg, "tests" | "test" | "__tests__" | "spec" | "e2e"))
        || name.contains(".test.")
        || name.contains(".spec.")
        || name.contains("_test.")
        || name.starts_with("test_")
}

/// Added plus removed lines against `HEAD`; a file git does not track counts all its lines.
fn changed_lines(root: &Path, files: &[String]) -> usize {
    files
        .iter()
        .map(|file| {
            if is_new_file(root, file) {
                return line_count(root, file);
            }
            numstat(root, file).unwrap_or_else(|| line_count(root, file))
        })
        .sum()
}

fn numstat(root: &Path, file: &str) -> Option<usize> {
    let out = Command::new("git")
        .args(["diff", "--numstat", "HEAD", "--", file])
        .current_dir(root)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut total = 0usize;
    for line in text.lines() {
        let mut cols = line.split_whitespace();
        let added: usize = cols.next()?.parse().ok()?;
        let removed: usize = cols.next()?.parse().ok()?;
        total += added + removed;
    }
    Some(total)
}

/// Not in `HEAD`: untracked, newly added, or there is no git history at all.
fn is_new_file(root: &Path, file: &str) -> bool {
    Command::new("git")
        .args(["cat-file", "-e", &format!("HEAD:{file}")])
        .current_dir(root)
        .output()
        .map_or(true, |out| !out.status.success())
}

fn line_count(root: &Path, file: &str) -> usize {
    std::fs::read_to_string(root.join(file)).map_or(0, |text| text.lines().count())
}
