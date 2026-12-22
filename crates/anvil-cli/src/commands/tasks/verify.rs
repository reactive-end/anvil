//! `anvil tasks verify`: running a task's verification command and recording the result.

use super::*;

pub(super) fn cmd_verify(root: &Path, task_id: &str, record: bool) -> Result<()> {
    let task = read_single_task(root, task_id)?;
    let Some(verify_cmd) = task.verify.as_deref() else {
        println!(
            "{} {} (`verify: null`) — manual/runtime acceptance required",
            ui::yellow("MANUAL"),
            ui::cyan(task_id)
        );
        return Ok(());
    };
    let config = AnvilConfig::load_or_default(root)?;
    let timeout = config.tier_budgets.tier1_timeout();
    let timed = run_verify_shell(root, verify_cmd, timeout)?;
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&timed.stdout),
        String::from_utf8_lossy(&timed.stderr)
    );
    let compressed = compress_output(
        Some(root),
        &format!("verify-{task_id}"),
        timed.status_code,
        &combined,
        config.tier_budgets.compressor_max_lines,
        config.tier_budgets.compressor_max_tokens,
    )?;
    let _ = record_active_command_outcome(root, verify_cmd, compressed.passed);
    if record {
        let ev = verification::run_evidence(timed.status_code, &compressed.summary);
        verification::record_run(root, task_id, verify_cmd, compressed.passed)?;
        record_verify_result(root, task_id, compressed.passed, &ev)?;
    }
    print_verify_result(task_id, &compressed);
    if !compressed.passed {
        return Err(ExitCodeError::silent(timed.status_code).into());
    }
    Ok(())
}

pub(super) fn print_verify_result(
    task_id: &str,
    compressed: &anvil_core::traits::CompressedOutput,
) {
    if compressed.passed {
        println!("{} {}: {}", ui::green("PASS"), ui::cyan(task_id), compressed.summary);
    } else {
        println!("{} {}: {}", ui::red("FAIL"), ui::cyan(task_id), compressed.summary);
        for line in &compressed.lines {
            println!("  {line}");
        }
    }
}

pub(crate) fn run_verify_shell(
    root: &Path,
    raw_cmd: &str,
    timeout: Duration,
) -> Result<TimedOutput> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut command = Command::new("cmd");
        command.args(["/D", "/S", "/C"]).raw_arg(format!("\"{raw_cmd}\"")).current_dir(root);
        run_command_with_timeout(&mut command, timeout)
            .with_context(|| format!("failed to run verify command `{raw_cmd}`"))
    }
    #[cfg(not(windows))]
    {
        let mut command = Command::new("sh");
        command.args(["-c", raw_cmd]).current_dir(root);
        run_command_with_timeout(&mut command, timeout)
            .with_context(|| format!("failed to run verify command `{raw_cmd}`"))
    }
}

/// Records a verification run on the task: a pass closes it when it may close (in orchestrator
/// mode, after its review), and saves the work record when it does.
fn record_verify_result(root: &Path, task_id: &str, passed: bool, ev: &str) -> Result<()> {
    let author = resolve_author(root)?;
    let reviewed = anvil_tasks::review::ensure_reviewed(root, task_id);
    if let Err(err) = &reviewed
        && passed
    {
        eprintln!("verify: recorded as in progress, not done: {err:#}");
    }
    let st = if passed && reviewed.is_ok() { TaskStatus::Done } else { TaskStatus::InProgress };
    let (task, _) = record_task_progress(
        root,
        task_id,
        &author,
        ProgressUpdate { status: st, summary: ev, evidence: Some(ev), ..ProgressUpdate::default() },
    )?;
    if st == TaskStatus::Done
        && let Err(err) = record_closed_task(root, &author, &task, ev, Some(ev))
    {
        eprintln!("memory: work record not saved: {err:#}");
    }
    Ok(())
}
