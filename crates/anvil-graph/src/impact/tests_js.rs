//! JavaScript and TypeScript test runs: Vitest, Jest (through the project's own script when it
//! starts Jest its own way), and `node --test`.

use std::fs;
use std::path::{Path, PathBuf};

use anvil_core::config::AnvilConfig;
use anvil_core::fs_util::resolve_local_or_path_bin;
use anvil_core::traits::{CompressedOutput, SkipReason};
use anyhow::Result;
use serde_json::Value;

use super::declared;
use super::tests_runner::{exec_compressed, group_by_subrepo, resolve_bin_subrepo_or_root};

/// A `test` script made of several commands, or one that never ends, cannot take a file list.
const COMPOSITE: &[&str] = &["&&", "||", ";", "|", "--watch"];
/// Programs that run Jest with a configuration of their own.
const JEST_WRAPPERS: &[&str] = &["react-scripts", "craco"];

pub(super) fn run_js_tests(
    repo_root: &Path,
    config: &AnvilConfig,
    files: &[&str],
) -> Result<Vec<CompressedOutput>> {
    let mut outputs = Vec::new();
    for (work_dir, rel_files) in group_by_subrepo(repo_root, config, files) {
        let refs: Vec<&str> = rel_files.iter().map(String::as_str).collect();
        outputs.push(run_package_tests(repo_root, &work_dir, config, &refs)?);
    }
    Ok(outputs)
}

fn run_package_tests(
    repo_root: &Path,
    work_dir: &Path,
    config: &AnvilConfig,
    files: &[&str],
) -> Result<CompressedOutput> {
    let run = |bin: &Path, label: &str, base: &[&str], files: &[&str]| {
        let args: Vec<&str> = base.iter().chain(files).copied().collect();
        exec_compressed(repo_root, work_dir, config, bin, label, &args)
    };
    let find = |bin: &str| resolve_bin_subrepo_or_root(work_dir, repo_root, bin);

    if let Some(vitest) = find("vitest") {
        return run(&vitest, "vitest related", &["related", "--run"], files);
    }
    if let Some(jest) = find("jest") {
        if let Some((manager, args)) = jest_through_script(work_dir) {
            return run(&manager, "npm test (jest --findRelatedTests)", &args, files);
        }
        return run(&jest, "jest --findRelatedTests", &["--findRelatedTests"], files);
    }
    if uses_node_test(work_dir, repo_root) {
        let Some(node) = find("node") else {
            return Ok(declared::missing("node --test", true, "install Node.js"));
        };
        let tests: Vec<&str> = files.iter().copied().filter(|p| is_js_test_path(p)).collect();
        return run(&node, "node --test", &["--test"], &tests);
    }
    let packages = ["vitest", "jest", "react-scripts"];
    if declared::in_package_json(&[work_dir, repo_root], &packages) {
        return Ok(declared::missing("vitest/jest", true, "install the project's packages"));
    }
    let why = "Anvil targets vitest, jest and `node --test`; run this project's own test script";
    Ok(CompressedOutput::skipped("vitest/jest", why, SkipReason::NotConfigured))
}

/// The package manager call that runs Jest the way the project does, when its `test` script passes
/// Node flags, environment, or a config the bare `jest` binary would miss.
fn jest_through_script(work_dir: &Path) -> Option<(PathBuf, Vec<&'static str>)> {
    let script = test_script(work_dir)?;
    if !starts_jest_its_own_way(&script) {
        return None;
    }
    let (manager, args): (&str, &[&str]) = if work_dir.join("pnpm-lock.yaml").is_file() {
        ("pnpm", &["test", "--findRelatedTests"])
    } else if work_dir.join("yarn.lock").is_file() {
        ("yarn", &["test", "--findRelatedTests"])
    } else {
        ("npm", &["test", "--", "--findRelatedTests"])
    };
    Some((resolve_local_or_path_bin(work_dir, manager)?, args.to_vec()))
}

fn starts_jest_its_own_way(script: &str) -> bool {
    if COMPOSITE.iter().any(|op| script.contains(op)) {
        return false;
    }
    let words: Vec<&str> = script.split_whitespace().collect();
    let runs_jest = words.iter().any(|w| w.contains("jest") || JEST_WRAPPERS.contains(w));
    let plain = words.first() == Some(&"jest")
        && !words.iter().any(|w| w.starts_with("--config") || *w == "-c" || *w == "--projects");
    runs_jest && !plain
}

fn test_script(dir: &Path) -> Option<String> {
    let manifest = read_manifest(&dir.join("package.json"))?;
    manifest.get("scripts")?.get("test")?.as_str().map(str::to_owned)
}

fn read_manifest(path: &Path) -> Option<Value> {
    serde_json::from_str(&fs::read_to_string(path).ok()?).ok()
}

fn uses_node_test(work_dir: &Path, repo_root: &Path) -> bool {
    let own = work_dir.join("package.json");
    let manifest = if own.is_file() { own } else { repo_root.join("package.json") };
    let Some(manifest) = read_manifest(&manifest) else {
        return false;
    };
    manifest.get("scripts").and_then(Value::as_object).is_some_and(|scripts| {
        scripts
            .iter()
            .filter(|(k, _)| *k == "test" || k.starts_with("test:"))
            .filter_map(|(_, v)| v.as_str())
            .any(runs_node_test)
    })
}

fn runs_node_test(cmd: &str) -> bool {
    let parts: Vec<&str> = cmd.split_whitespace().collect();
    parts.iter().any(|p| *p == "node" || *p == "node.exe")
        && parts.iter().any(|p| *p == "--test" || p.starts_with("--test="))
}

fn is_js_test_path(raw: &str) -> bool {
    let lower = raw.replace('\\', "/").to_ascii_lowercase();
    let fname = lower.rsplit('/').next().unwrap_or(&lower);
    lower.starts_with("test/")
        || lower.starts_with("tests/")
        || lower.contains("/test/")
        || lower.contains("/tests/")
        || fname.contains(".test.")
        || fname.contains(".spec.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_jest_script_with_its_own_flags_runs_through_the_script() {
        for own in [
            "node --experimental-vm-modules ./node_modules/jest/bin/jest.js",
            "cross-env NODE_OPTIONS=--experimental-vm-modules jest",
            "jest --config ./test/jest-e2e.json",
            "react-scripts test",
        ] {
            assert!(starts_jest_its_own_way(own), "{own}");
        }
        for other in ["jest", "jest --coverage", "npm run lint && jest --config a.js", "mocha"] {
            assert!(!starts_jest_its_own_way(other), "{other}");
        }
    }
}
