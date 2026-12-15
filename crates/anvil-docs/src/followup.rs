//! What finished work leaves for the living docs: concepts of the changed code that were not
//! refreshed or still hold the template hints, and changed modules no concept documents yet.
//!
//! Read-only: it names the commands for the agent, it never writes a concept (prose is the
//! agent's). [`for_task`] answers the close of a task with everything worth a look; [`for_turn`]
//! answers the end of a turn, where the agent is held back, so it only lists large changes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anvil_core::config::AnvilConfig;
use anvil_graph::builder::{is_indexable, update_file};
use anvil_graph::model::CodeGraph;
use anvil_graph::store;
use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::bundle::{self, Bundle};
use crate::changes::{Changes, Documented};
use crate::concept::{Concept, scan_all};
use crate::drift::documenting;
use crate::lang;
use crate::paths::PathMatcher;
use crate::scaffold::{self, ModulePlan};

/// Changed lines (added plus removed; a new file counts all its lines) from which a module the
/// work changed deserves a concept of its own.
pub const WORTH_LINES: usize = 30;

/// A module the work changed that no concept documents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NewModule {
    pub project: String,
    /// Module path inside the bundle, as `anvil docs new` takes it.
    pub module: String,
    /// Repo-relative globs for `--paths`.
    pub paths: Vec<String>,
    /// The changed files inside the module.
    pub files: Vec<String>,
    pub changed_lines: usize,
}

impl NewModule {
    /// The concept's key once it exists.
    pub fn key(&self) -> String {
        format!("{}/{}", self.project, self.module)
    }

    /// The command that creates the concept.
    pub fn create_command(&self) -> String {
        let globs: Vec<String> = self.paths.iter().map(|p| format!("'{p}'")).collect();
        format!(
            "anvil docs new {} --project {} --paths {}",
            self.module,
            self.project,
            globs.join(" ")
        )
    }
}

/// The docs work left behind.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct DocsFollowup {
    /// Keys (`project/module`) of concepts documenting changed code, not refreshed since the start.
    pub refresh: Vec<String>,
    /// Keys of concepts documenting changed code that still hold the template hints.
    pub fill: Vec<String>,
    /// Modules worth a concept.
    pub create: Vec<NewModule>,
    /// The repository has no docs bundle, and the work changed enough code to start one.
    pub no_bundle: bool,
    /// Files of the work whose concepts were all refreshed since it started: nothing left to do.
    #[serde(skip)]
    pub settled: Vec<String>,
}

impl DocsFollowup {
    pub fn is_empty(&self) -> bool {
        self.refresh.is_empty() && self.fill.is_empty() && self.create.is_empty() && !self.no_bundle
    }

    /// One instruction per line, for the agent that closed the task.
    pub fn instructions(&self) -> Vec<String> {
        let mut out = Vec::new();
        for key in &self.refresh {
            out.push(format!(
                "Docs: `{key}` documents code this task changed and was not refreshed. If behaviour, contract, or invariants changed, update its prose; then run `anvil docs refresh {key}`."
            ));
        }
        for key in &self.fill {
            out.push(format!(
                "Docs: `{key}` documents code this task changed but still has template hints. Replace every hint with real text about the code, then run `anvil docs refresh {key}`."
            ));
        }
        if self.no_bundle {
            let next = if self.create.is_empty() {
                "`anvil docs init`, then `anvil docs scaffold`, and fill the concepts of the modules this task touched"
            } else {
                "run `anvil docs init`, then document the modules this task changed, listed next"
            };
            out.push(format!(
                "Docs: this repository has no living docs yet and this task changed enough code to start them: {next} (the `living-docs` skill explains how)."
            ));
        }
        for module in &self.create {
            out.push(format!(
                "Docs: this task changed `{}` ({} file(s), {} lines) and no concept documents it. Document it now: `{}`, replace every hint with real Purpose, Responsibilities, Public interface prose and Invariants, then `anvil docs refresh {}` and `anvil docs check`.",
                module.module,
                module.files.len(),
                module.changed_lines,
                module.create_command(),
                module.key()
            ));
        }
        out
    }
}

/// How much of the work is worth naming.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Detail {
    /// Any change of documented code, and any new file of an undocumented module.
    Everything,
    /// Only concepts and modules with at least [`WORTH_LINES`] changed lines.
    LargeOnly,
}

/// The follow-up for a task that touched `files` (repo-relative) and started at `since`.
pub fn for_task(
    root: &Path,
    config: &AnvilConfig,
    files: &[String],
    since: Option<DateTime<Utc>>,
) -> DocsFollowup {
    collect(root, config, files, since, &Documented::new(), Detail::Everything)
}

/// The follow-up for the end of a turn whose work, on `files`, began at `since`: only what is
/// large enough to keep the agent from finishing. `documented` is what earlier turns settled.
pub fn for_turn(
    root: &Path,
    config: &AnvilConfig,
    files: &[String],
    since: DateTime<Utc>,
    documented: &Documented,
) -> DocsFollowup {
    collect(root, config, files, Some(since), documented, Detail::LargeOnly)
}

fn collect(
    root: &Path,
    config: &AnvilConfig,
    files: &[String],
    since: Option<DateTime<Utc>>,
    documented: &Documented,
    detail: Detail,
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
    let changes = Changes::since(root, since);
    let mut bundles = bundle::existing(root, config);
    if bundles.is_empty() {
        followup.no_bundle = changes.lines(root, &sources) >= WORTH_LINES;
        if !followup.no_bundle {
            return followup;
        }
        bundles = bundle::planned(root, config, None).unwrap_or_default();
    }
    let concepts = scan_all(root, &bundles, false);
    let mut touched: BTreeMap<String, (&Concept, Vec<String>)> = BTreeMap::new();
    let mut undocumented = Vec::new();
    for file in &sources {
        let hits = documenting(&concepts, file);
        if hits.is_empty() {
            undocumented.push(file.clone());
        }
        for concept in hits {
            let entry = touched.entry(concept.key()).or_insert_with(|| (concept, Vec::new()));
            entry.1.push(file.clone());
        }
    }
    let (mut settled, mut open) = (BTreeSet::new(), BTreeSet::new());
    for (key, (concept, files)) in touched {
        let large = changes.undocumented_lines(root, &files, documented) >= WORTH_LINES;
        let refreshed = refreshed_since(concept, since);
        if refreshed { &mut settled } else { &mut open }.extend(files);
        if detail == Detail::LargeOnly && !large {
            continue;
        }
        if (large || refreshed) && has_hints(concept) {
            followup.fill.push(key);
        } else if !refreshed {
            followup.refresh.push(key);
        }
    }
    followup.settled = settled.difference(&open).cloned().collect();
    if !undocumented.is_empty()
        && let Some(graph) = load_graph(root, config, &undocumented)
    {
        followup.create = new_modules(root, &graph, &bundles, &undocumented, &changes, detail);
    }
    followup
}

fn refreshed_since(concept: &Concept, since: Option<DateTime<Utc>>) -> bool {
    let Some(since) = since else {
        return false;
    };
    concept.doc.generated().and_then(|g| g.instant()).is_some_and(|at| at >= since)
}

/// The concept was created and nobody wrote (all of) its sections.
fn has_hints(concept: &Concept) -> bool {
    std::fs::read_to_string(&concept.path).is_ok_and(|text| lang::has_hints(&text))
}

/// Groups the undocumented files by the module `anvil docs scaffold` would plan for them and keeps
/// the modules with enough changed lines, or with a new file when `detail` asks for everything.
fn new_modules(
    root: &Path,
    graph: &CodeGraph,
    bundles: &[Bundle],
    files: &[String],
    changes: &Changes,
    detail: Detail,
) -> Vec<NewModule> {
    let mut grouped: BTreeMap<(String, String), (ModulePlan, Vec<String>)> = BTreeMap::new();
    let mut loose: Vec<&String> = files.iter().collect();
    for bundle in bundles {
        for plan in scaffold::plan(graph, bundle, None) {
            let globs: Vec<String> =
                std::iter::once(&plan.glob).chain(&plan.roots).cloned().collect();
            let Ok(matcher) = PathMatcher::new(&globs) else {
                continue;
            };
            let inside: Vec<String> =
                files.iter().filter(|f| matcher.is_match(f)).cloned().collect();
            loose.retain(|file| !inside.contains(file));
            if !inside.is_empty() {
                grouped
                    .entry((bundle.project.clone(), plan.module.clone()))
                    .or_insert_with(|| (plan.clone(), Vec::new()))
                    .1
                    .extend(inside);
            }
        }
    }
    let alone = loose.into_iter().filter_map(|file| {
        let changed_lines = changes.lines(root, std::slice::from_ref(file));
        let (project, module) = bundles.iter().find_map(|b| scaffold::loose_module(b, file))?;
        (changed_lines >= WORTH_LINES).then(|| NewModule {
            project,
            module,
            paths: vec![file.clone()],
            files: vec![file.clone()],
            changed_lines,
        })
    });
    let mut modules: Vec<NewModule> = grouped
        .into_iter()
        .filter_map(|((project, module), (plan, files))| {
            let changed_lines = changes.lines(root, &files);
            let has_new_file =
                detail == Detail::Everything && files.iter().any(|f| changes.is_new(f));
            (has_new_file || changed_lines >= WORTH_LINES).then(|| NewModule {
                project,
                module,
                paths: std::iter::once(plan.glob).chain(plan.roots).collect(),
                files,
                changed_lines,
            })
        })
        .collect();
    modules.extend(alone);
    modules
}

/// The stored graph, with `files` added when a shell command wrote them and no hook indexed them.
fn load_graph(root: &Path, config: &AnvilConfig, files: &[String]) -> Option<CodeGraph> {
    let mut graph = store::load_binary(&store::default_bin_path(root)).ok()?;
    for file in files {
        if !graph.file_hashes.contains_key(file) {
            // A file that cannot be indexed has no module to document.
            let _ = update_file(&mut graph, root, file, config);
        }
    }
    Some(graph)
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
