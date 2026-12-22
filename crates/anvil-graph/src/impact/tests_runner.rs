//! Targeted Tier 1 test runner executing only impacted test suites via `anvil_core::compressor`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anvil_core::compressor::compress_output;
use anvil_core::config::AnvilConfig;
use anvil_core::fs_util::{resolve_godot_bin, resolve_local_or_path_bin};
use anvil_core::git::base_checkout::original_of;
use anvil_core::proc_util::run_command_with_timeout;
use anvil_core::traits::{CompressedOutput, SkipReason};
use anyhow::Result;

use super::declared;
use super::tests_js::run_js_tests;
use super::tests_native::{run_kotlin_tests, run_php_tests, run_rust_tests};
use super::typecheck_godot::resolve_godot_project_for_script;

/// Runs targeted test runners for `related_tests`. An absent runner yields a skipped output that
/// says whether the project expected it.
pub fn run_impacted_tests(
    repo_root: &Path,
    config: &AnvilConfig,
    related_tests: &[String],
) -> Result<Vec<CompressedOutput>> {
    let runs = run_test_groups(repo_root, config, related_tests)?;
    Ok(runs.into_iter().flat_map(|run| run.outputs).collect())
}

/// The test files of one language and what their runner said.
#[derive(Debug)]
pub struct TestRun {
    pub files: Vec<String>,
    pub outputs: Vec<CompressedOutput>,
}

impl TestRun {
    pub fn failed(&self) -> bool {
        self.outputs.iter().any(|out| out.skip.is_none() && !out.passed)
    }

    /// Every runner ran and passed.
    pub fn passed(&self) -> bool {
        !self.outputs.is_empty() && self.outputs.iter().all(|out| out.skip.is_none() && out.passed)
    }
}

/// [`run_impacted_tests`], with the files each result is about.
pub fn run_test_groups(
    repo_root: &Path,
    config: &AnvilConfig,
    related_tests: &[String],
) -> Result<Vec<TestRun>> {
    type Runner = fn(&Path, &AnvilConfig, &[&str]) -> Result<Vec<CompressedOutput>>;
    let buckets = partition_tests(related_tests);
    let groups: [(Vec<&str>, Runner); 7] = [
        (buckets.js_ts, run_js_tests),
        (buckets.python, |root, cfg, files| {
            run_simple_file_runner(root, cfg, "pytest", &[], files)
        }),
        (buckets.dart, |root, cfg, files| Ok(vec![run_dart_flutter_tests(root, cfg, files)?])),
        (buckets.kotlin, |root, cfg, files| Ok(vec![run_kotlin_tests(root, cfg, files)?])),
        (buckets.rust, run_rust_tests),
        (buckets.php, run_php_tests),
        (buckets.godot, |root, cfg, files| Ok(vec![run_godot_gut_tests(root, cfg, files)?])),
    ];
    let mut runs = Vec::new();
    for (files, runner) in groups {
        if !files.is_empty() {
            let outputs = runner(repo_root, config, &files)?;
            runs.push(TestRun { files: files.into_iter().map(str::to_owned).collect(), outputs });
        }
    }
    Ok(runs)
}

#[derive(Default)]
struct TestBuckets<'a> {
    js_ts: Vec<&'a str>,
    python: Vec<&'a str>,
    dart: Vec<&'a str>,
    kotlin: Vec<&'a str>,
    rust: Vec<&'a str>,
    php: Vec<&'a str>,
    godot: Vec<&'a str>,
}

fn partition_tests<'a>(related_tests: &'a [String]) -> TestBuckets<'a> {
    let mut buckets = TestBuckets::default();
    for raw in related_tests {
        let lower = raw.to_ascii_lowercase();
        if lower.ends_with(".py") {
            buckets.python.push(raw.as_str());
        } else if lower.ends_with(".dart") {
            buckets.dart.push(raw.as_str());
        } else if lower.ends_with(".kt") {
            buckets.kotlin.push(raw.as_str());
        } else if lower.ends_with(".rs") {
            buckets.rust.push(raw.as_str());
        } else if lower.ends_with(".php") && !lower.ends_with(".blade.php") {
            buckets.php.push(raw.as_str());
        } else if is_godot_test_path(&lower) {
            buckets.godot.push(raw.as_str());
        } else if lower.ends_with(".ts")
            || lower.ends_with(".tsx")
            || lower.ends_with(".js")
            || lower.ends_with(".jsx")
            || lower.ends_with(".mjs")
            || lower.ends_with(".cjs")
        {
            buckets.js_ts.push(raw.as_str());
        }
    }
    buckets
}

fn run_dart_flutter_tests(
    repo_root: &Path,
    config: &AnvilConfig,
    files: &[&str],
) -> Result<CompressedOutput> {
    let uses_flutter =
        fs::read_to_string(repo_root.join("pubspec.yaml")).is_ok_and(|s| s.contains("flutter:"));
    if uses_flutter && let Some(flutter) = resolve_local_or_path_bin(repo_root, "flutter") {
        let mut args = vec!["test"];
        args.extend_from_slice(files);
        return exec_compressed(repo_root, repo_root, config, &flutter, "flutter test", &args);
    }
    if let Some(dart) = resolve_local_or_path_bin(repo_root, "dart") {
        let mut args = vec!["test"];
        args.extend_from_slice(files);
        return exec_compressed(repo_root, repo_root, config, &dart, "dart test", &args);
    }
    Ok(declared::missing("dart/flutter", true, "install the Dart or Flutter SDK"))
}

fn run_simple_file_runner(
    repo_root: &Path,
    config: &AnvilConfig,
    bin: &str,
    base_args: &[&str],
    files: &[&str],
) -> Result<Vec<CompressedOutput>> {
    let mut outputs = Vec::new();
    for (work_dir, rel_files) in group_by_subrepo(repo_root, config, files) {
        let Some(bin_path) = resolve_bin_subrepo_or_root(&work_dir, repo_root, bin) else {
            let own_files = ["pytest.ini", "conftest.py"];
            let declared = declared::in_python_project(&work_dir, &own_files, &[bin])
                || declared::in_python_project(repo_root, &own_files, &[bin]);
            outputs.push(declared::missing(bin, declared, "install the project's test extras"));
            continue;
        };
        let mut args = base_args.to_vec();
        let refs: Vec<&str> = rel_files.iter().map(String::as_str).collect();
        args.extend_from_slice(&refs);
        outputs.push(exec_compressed(repo_root, &work_dir, config, &bin_path, bin, &args)?);
    }
    Ok(outputs)
}

pub(super) fn resolve_bin_subrepo_or_root(
    work_dir: &Path,
    repo_root: &Path,
    bin: &str,
) -> Option<PathBuf> {
    // A checkout of an earlier commit has no installed packages: the repository's own serve it.
    if let (Some(work_dir), Some(repo_root)) = (original_of(work_dir), original_of(repo_root)) {
        return resolve_bin_subrepo_or_root(&work_dir, &repo_root, bin);
    }
    resolve_local_or_path_bin(work_dir, bin).or_else(|| {
        (work_dir != repo_root).then(|| resolve_local_or_path_bin(repo_root, bin)).flatten()
    })
}

pub(super) fn group_by_subrepo(
    repo_root: &Path,
    config: &AnvilConfig,
    files: &[&str],
) -> Vec<(PathBuf, Vec<String>)> {
    let mut grouped: BTreeMap<PathBuf, Vec<String>> = BTreeMap::new();
    for &file in files {
        let norm = file.trim_start_matches("./").replace('\\', "/");
        let matched = config
            .subrepos
            .iter()
            .filter(|s| s.path != "." && !s.path.is_empty())
            .filter_map(|s| {
                let sub_norm = s.path.trim_matches(['/', '\\']).replace('\\', "/");
                norm.strip_prefix(&format!("{sub_norm}/"))
                    .map(|rest| (sub_norm.len(), s.path.clone(), rest.to_owned()))
            })
            .max_by_key(|(len, _, _)| *len);
        if let Some((_, sub_path, stripped)) = matched {
            grouped.entry(repo_root.join(sub_path)).or_default().push(stripped);
        } else {
            grouped.entry(repo_root.to_path_buf()).or_default().push((*file).to_owned());
        }
    }
    grouped.into_iter().collect()
}

pub(super) fn exec_compressed(
    log_root: &Path,
    work_dir: &Path,
    config: &AnvilConfig,
    bin_path: &Path,
    label: &str,
    args: &[&str],
) -> Result<CompressedOutput> {
    let timeout = config.tier_budgets.tier1_timeout();
    let mut cmd = Command::new(bin_path);
    cmd.args(args).current_dir(work_dir);
    let timed = match run_command_with_timeout(&mut cmd, timeout) {
        Ok(out) => out,
        Err(err) => {
            return compress_output(
                Some(log_root),
                label,
                1,
                &format!("failed to execute `{}`: {err}", bin_path.display()),
                config.tier_budgets.compressor_max_lines,
                config.tier_budgets.compressor_max_tokens,
            );
        }
    };
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&timed.stdout),
        String::from_utf8_lossy(&timed.stderr)
    );
    compress_output(
        Some(log_root),
        label,
        timed.status_code,
        &combined,
        config.tier_budgets.compressor_max_lines,
        config.tier_budgets.compressor_max_tokens,
    )
}

fn is_godot_test_path(lower: &str) -> bool {
    if !lower.ends_with(".gd") {
        return false;
    }
    let fname = lower.rsplit('/').next().unwrap_or(lower);
    lower.starts_with("test/")
        || lower.starts_with("tests/")
        || lower.contains("/test/")
        || lower.contains("/tests/")
        || fname.ends_with("_test.gd")
        || fname.starts_with("test_")
}

fn run_godot_gut_tests(
    repo_root: &Path,
    config: &AnvilConfig,
    files: &[&str],
) -> Result<CompressedOutput> {
    let (proj_dir, _) = resolve_godot_project_for_script(repo_root, files[0]);
    if !proj_dir.join("addons/gut/gut_cmdln.gd").is_file() {
        let why = "addons/gut/gut_cmdln.gd not found";
        return Ok(CompressedOutput::skipped("godot-gut", why, SkipReason::NotConfigured));
    }
    let Some(bin) = resolve_godot_bin() else {
        return Ok(declared::missing("godot-gut", true, "install Godot or set GODOT_BIN"));
    };
    let res_tests: Vec<String> = files
        .iter()
        .map(|f| {
            let (_, sub_rel) = resolve_godot_project_for_script(repo_root, f);
            format!("res://{sub_rel}")
        })
        .collect();
    let gtest_arg = format!("-gtest={}", res_tests.join(","));
    let proj_str = proj_dir.to_string_lossy().into_owned();
    let args =
        ["--headless", "-s", "--path", &proj_str, "addons/gut/gut_cmdln.gd", "-gexit", &gtest_arg];
    exec_compressed(repo_root, &proj_dir, config, &bin, "godot gut", &args)
}
