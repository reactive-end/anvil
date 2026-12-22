//! `anvil eval`: evals of the harness itself, run per release. The guards are checked in both
//! directions on a fresh repository (and on the project's own cases), the gates on work that must
//! not pass, and the context Anvil adds to every session against a baseline, so a release that
//! blocks everyday work, lets an attack through, answers with a false green, or grows the prompt is
//! caught before it ships.

mod builtin;
mod cases;
mod footprint;
mod gates;

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde_json::json;

use crate::cli::subcmds::EvalSubcmd;
use crate::commands::ExitCodeError;
use cases::CaseResult;

/// Executes `anvil eval run`.
pub fn execute(root: &Path, sub: EvalSubcmd) -> Result<()> {
    let EvalSubcmd::Run { update_baseline, json } = sub;
    let scratch = Scratch::new()?;
    let mut results = Vec::new();
    for case in builtin::cases() {
        results.push(cases::run(scratch.root(), Some(scratch.home()), &case)?);
    }
    // Before the gates: they save a memory, which the next session start announces.
    let metrics = footprint::measure(scratch.root(), scratch.home())?;
    results.extend(gates::run(scratch.root(), scratch.home()));
    let builtin_count = results.len();
    for case in cases::project(root)? {
        results.push(cases::run(root, None, &case)?);
    }
    if update_baseline {
        footprint::save_baseline(root, &metrics)?;
    }
    let comparisons = footprint::compare(root, &metrics);
    let failed = results.iter().filter(|r| !r.passed).count();
    let regressed = comparisons.iter().filter(|c| c.regressed).count();
    if json {
        let report = json!({
            "cases": results, "builtin_cases": builtin_count, "failed": failed,
            "footprint": comparisons, "regressed": regressed,
        });
        println!("{report}");
    } else {
        print_report(&results, builtin_count, &comparisons);
    }
    if failed + regressed > 0 {
        return Err(ExitCodeError::with_message(
            1,
            format!("eval: {failed} case(s) failed, {regressed} footprint regression(s)"),
        )
        .into());
    }
    Ok(())
}

fn print_report(results: &[CaseResult], builtin: usize, comparisons: &[footprint::Comparison]) {
    println!("cases ({builtin} built-in, {} project):", results.len() - builtin);
    for r in results {
        let mark = if r.passed { "ok  " } else { "FAIL" };
        let detail = if r.detail.is_empty() { String::new() } else { format!(" — {}", r.detail) };
        println!("  {mark} {} [{}] {}ms{detail}", r.name, r.decision, r.elapsed_ms);
    }
    println!("footprint (bytes, ~tokens = bytes / 4):");
    for c in comparisons {
        let base = c.baseline.map_or("no baseline".to_owned(), |b| {
            let delta = (c.bytes as f64 - b as f64) * 100.0 / (b.max(1) as f64);
            format!("baseline {b} ({delta:+.1}%)")
        });
        let mark = if c.regressed { "REGRESSED" } else { "ok" };
        println!("  {:<16} {:>7} ~{:>6} tokens  {base}  {mark}", c.metric, c.bytes, c.bytes / 4);
    }
}

/// A fresh git repository initialised by this Anvil, with its own global home, so the built-in
/// cases and the footprint do not depend on the project or the person's settings.
struct Scratch {
    dir: tempfile::TempDir,
    home: tempfile::TempDir,
}

impl Scratch {
    fn new() -> Result<Self> {
        let scratch = Self { dir: tempfile::tempdir()?, home: tempfile::tempdir()? };
        let git = Command::new("git").args(["init", "-q"]).current_dir(scratch.root()).output();
        if !git.context("git is needed for anvil eval")?.status.success() {
            bail!("git init failed in the eval scratch repository");
        }
        std::fs::create_dir_all(scratch.root().join("src"))?;
        std::fs::write(scratch.root().join("src/main.rs"), "fn main() {}\n")?;
        let init = cases::anvil_command()?
            .args(["init", "--adapter", "claude", "--sonar", "no", "--architecture", "none"])
            .current_dir(scratch.root())
            .env("ANVIL_HOME", scratch.home())
            .env("ANVIL_NO_AUTO_DAEMON", "1")
            .env("NO_COLOR", "1")
            .output()?;
        if !init.status.success() {
            bail!("anvil init failed: {}", String::from_utf8_lossy(&init.stderr));
        }
        Ok(scratch)
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn home(&self) -> &Path {
        self.home.path()
    }
}
