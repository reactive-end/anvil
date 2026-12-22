//! Tells the failed tests of a change apart: the ones that fail again, the ones that pass when run
//! again on the same code, and, with `--against-base`, the ones that failed before the change.

use std::path::Path;

use anvil_core::circuit_breaker::fingerprint;
use anvil_core::config::AnvilConfig;
use anvil_core::git::base_checkout::BaseCheckout;
use anvil_core::test_history::{self, TestHistory};
use anvil_core::traits::CompressedOutput;
use anvil_graph::impact::{TestRun, run_test_groups};
use anyhow::Result;
use chrono::Utc;

use crate::ui;

/// Files run again one by one after a failure; the rest keep the verdict of the first run.
const MAX_RERUNS: usize = 8;

/// What the failed tests are judged with.
pub(super) struct Failures<'a> {
    pub root: &'a Path,
    pub config: &'a AnvilConfig,
    /// Key of the code under test; `None` when it could not be computed, and nothing is recorded.
    pub code: Option<&'a str>,
    /// The commit to run the failed files on as well.
    pub base: Option<&'a str>,
}

impl Failures<'_> {
    /// Runs the failed files of `run` again, says what each one did, and returns `false` when all of
    /// them are known to be unstable since before this change and pass now.
    pub fn count_against_the_change(&self, run: &TestRun) -> Result<bool> {
        let history = TestHistory::load(self.root);
        let named = named_files(run);
        let mut files = if named.is_empty() { run.files.clone() } else { named.clone() };
        files.sort_by_key(|file| std::cmp::Reverse(history.last_failure(file)));
        let all = files.len() <= MAX_RERUNS;
        files.truncate(MAX_RERUNS);

        let mut results: Vec<(String, bool)> = Vec::new();
        let mut broken: Vec<(String, Vec<CompressedOutput>)> = Vec::new();
        let mut excused = all && !named.is_empty();
        for file in files {
            let (passed, outputs) = run_alone(self.root, self.config, &file)?;
            if !passed {
                say(&file, "fails again on its own");
                results.push((file.clone(), false));
                broken.push((file, outputs));
            } else if named.contains(&file) {
                let known = self.code.is_some_and(|code| history.was_unstable_before(&file, code));
                say(&file, if known { KNOWN_UNSTABLE } else { UNSTABLE });
                excused &= known;
                results.extend([(file.clone(), false), (file, true)]);
            }
        }
        if let Some(code) = self.code {
            let _ = test_history::record(self.root, code, &results, Utc::now().timestamp_millis());
        }
        self.compare_with_base(&broken);
        Ok(!excused || !broken.is_empty())
    }

    /// A run on the base only informs: an installed package may lead back to the changed code, so
    /// failing there too does not clear the change.
    fn compare_with_base(&self, broken: &[(String, Vec<CompressedOutput>)]) {
        if broken.is_empty() {
            return;
        }
        let Some(commit) = self.base else {
            let hint = "`anvil check --against-base` runs them on the code before the change";
            println!("    {}", ui::dim(hint));
            return;
        };
        let checkout = match BaseCheckout::create(self.root, commit) {
            Ok(checkout) => checkout,
            Err(err) => {
                println!("    {} cannot check out {commit}: {err:#}", ui::warn_badge());
                return;
            }
        };
        for (file, now) in broken {
            let said = self.on_base(&checkout, commit, file, now);
            say(file, &said);
        }
    }

    fn on_base(
        &self,
        checkout: &BaseCheckout,
        commit: &str,
        file: &str,
        now: &[CompressedOutput],
    ) -> String {
        let commit = commit.get(..12).unwrap_or(commit);
        if !checkout.dir().join(file).is_file() {
            return format!("does not exist on {commit}: it is new in this change");
        }
        match run_alone(checkout.dir(), self.config, file) {
            Ok((true, _)) => format!("passes on {commit}: this change breaks it"),
            Ok((false, then)) if then.iter().any(|out| out.skip.is_some()) || then.is_empty() => {
                format!("could not run on {commit}")
            }
            Ok((false, then)) => {
                let same = error_print(now, self.root) == error_print(&then, checkout.dir());
                let how = if same { "with the same error" } else { "with another error" };
                format!("already fails on {commit}, {how}")
            }
            Err(err) => format!("could not run on {commit}: {err:#}"),
        }
    }
}

const UNSTABLE: &str = "passes when run again on the same code: it is unstable. Find what it depends on (time, order, shared state) before trusting it";
const KNOWN_UNSTABLE: &str =
    "passes when run again, and was unstable before this change: not counted";

fn say(file: &str, what: &str) {
    println!("    {} {what}", ui::cyan(file));
}

fn run_alone(
    root: &Path,
    config: &AnvilConfig,
    file: &str,
) -> Result<(bool, Vec<CompressedOutput>)> {
    let runs = run_test_groups(root, config, &[file.to_owned()])?;
    let passed = !runs.is_empty() && runs.iter().all(TestRun::passed);
    Ok((passed, runs.into_iter().flat_map(|run| run.outputs).collect()))
}

/// The files the failure names; one file alone needs no naming.
fn named_files(run: &TestRun) -> Vec<String> {
    if run.files.len() == 1 {
        return run.files.clone();
    }
    let failed = run.outputs.iter().filter(|out| out.skip.is_none() && !out.passed);
    let said: String = failed
        .flat_map(|out| std::iter::once(&out.summary).chain(&out.lines))
        .map(|line| line.replace('\\', "/") + "\n")
        .collect();
    let is_named = |file: &&String| {
        let name = file.rsplit('/').next().unwrap_or(file);
        said.contains(name)
    };
    run.files.iter().filter(is_named).cloned().collect()
}

/// A fingerprint of what the tools reported, whatever folder they ran in.
fn error_print(outputs: &[CompressedOutput], root: &Path) -> String {
    let dir = root.to_string_lossy().replace('\\', "/");
    let lines: Vec<String> = outputs
        .iter()
        .flat_map(|out| &out.lines)
        .map(|line| line.replace("\\\\", "/").replace('\\', "/").replace(&dir, ""))
        .collect();
    fingerprint(&lines.join("\n"))
}
