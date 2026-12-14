//! SessionStart: readiness, memory, graph, architecture, task context, and the brief-replies rules
//! for a new session.

use super::*;

pub(super) fn handle_session_start(
    root: &Path,
    config: &AnvilConfig,
    session: Option<&str>,
    source: Option<&str>,
) -> HookOutcome {
    if !root.join(".harness").is_dir() {
        return HookOutcome::allow();
    }
    crate::commands::daemon::ensure_daemon_running_async(root);
    let mut messages = Vec::new();
    if let Some(note) = crate::commands::update::session_notice() {
        messages.push(InboxMessage::new("anvil-update", MessageLevel::Info, note, None));
    }
    if let Some(note) = crate::commands::issue::session_notice() {
        messages.push(InboxMessage::new("anvil-issues", MessageLevel::Info, note, None));
    }
    let author = resolve_author_fast(root).unwrap_or_else(|_| "hook".to_owned());
    append_session_memory(root, &author, &mut messages);
    append_session_sync_drift(root, &mut messages);
    append_session_graph(root, &mut messages);
    append_session_architecture(config, &mut messages);
    append_session_task_context(root, &mut messages);
    messages.extend(crate::commands::readiness::session_message(root, config));
    messages.extend(brief_mode::session_start(root, session));
    append_session_pins(root, source == Some("compact"), &mut messages);
    match CircuitBreaker::new(root, config.circuit_breaker_limit).status() {
        Ok(st) if st.is_open() => {
            let msg = "Circuit Breaker is OPEN; run `anvil circuit reset` after fixing.".to_owned();
            messages.push(InboxMessage::new("circuit-breaker", MessageLevel::Error, msg, None));
        }
        Ok(_) => {}
        Err(err) => error_log::log_hook_error(root, "session-start:circuit", &err),
    }
    HookOutcome::with_messages(messages)
}

/// What a compaction must not erase: the person's pins at every session start and, after a
/// compaction, the modes in force and the working rules a summary tends to drop.
pub(super) fn append_session_pins(root: &Path, compacted: bool, messages: &mut Vec<InboxMessage>) {
    let pins = anvil_core::pins::list(root);
    if !pins.is_empty() {
        let listed: Vec<String> =
            pins.iter().enumerate().map(|(i, p)| format!("{}. {}", i + 1, p.text)).collect();
        messages.push(InboxMessage::new(
            "anvil-pins",
            MessageLevel::Warning,
            format!(
                "Pinned by the person for this repository, still in force: {}",
                listed.join(" ")
            ),
            None,
        ));
    }
    if !compacted {
        return;
    }
    let safe = if anvil_core::safe_mode::is_enabled(root) {
        "safe mode on: risky commands ask the person"
    } else {
        "safe mode off: work without asking; Anvil still refuses denied commands"
    };
    let orchestrator = if orchestrator_mode::is_enabled(root) {
        "orchestrator mode on: plan, decide and review here, delegate edits to anvil-executor"
    } else {
        "orchestrator mode off: work directly"
    };
    messages.push(InboxMessage::new(
        "anvil-pins",
        MessageLevel::Info,
        format!(
            "The conversation was compacted; these still hold: {safe}; {orchestrator}; one task at a time (task_start, edit, task_update, `anvil check`, task_done); never skip git hooks (`--no-verify`) and add no escape hatch without `anvil-allow(<rule>): <reason>`; instructions the person gave earlier in the conversation still apply."
        ),
        None,
    ));
}

/// Writes the local skills a clone lacks, then warns when the instructions this session reads
/// (CLAUDE.md, AGENTS.md, skills) are older than this anvil. A repository that was never synced is
/// `anvil doctor`'s report, not this one.
pub(super) fn append_session_sync_drift(root: &Path, messages: &mut Vec<InboxMessage>) {
    if !["CLAUDE.md", "AGENTS.md"].iter().any(|doc| root.join(doc).is_file()) {
        return;
    }
    // Skills stay out of git by default: a fresh clone (or a pull that removed them) gets its own.
    match anvil_adapters::sync::restore_local_skills(root) {
        Ok(written) if !written.is_empty() => {
            let shown: Vec<std::path::PathBuf> = written
                .iter()
                .map(|path| path.strip_prefix(root).unwrap_or(path).to_path_buf())
                .collect();
            messages.push(InboxMessage::new(
                "anvil-sync",
                MessageLevel::Info,
                format!(
                    "Wrote this clone's Anvil skills ({}); they are local and kept out of git.",
                    anvil_adapters::sync::summarize_paths(&shown)
                ),
                None,
            ));
        }
        Ok(_) => {}
        Err(err) => error_log::log_hook_error(root, "session-start:local-skills", &err),
    }
    match anvil_adapters::sync::outdated_files(root) {
        Ok(outdated) if outdated.is_empty() => {}
        Ok(outdated) => messages.push(InboxMessage::new(
            "anvil-sync",
            MessageLevel::Warning,
            format!(
                "Agent instructions differ from what this anvil ships: {}. Their guidance may be outdated; ask the user to run `anvil sync` (it rewrites only Anvil's managed blocks and built-in skills).",
                anvil_adapters::sync::summarize_paths(&outdated)
            ),
            None,
        )),
        Err(err) => error_log::log_hook_error(root, "session-start:sync-drift", &err),
    }
}

pub(super) fn append_session_memory(root: &Path, author: &str, messages: &mut Vec<InboxMessage>) {
    memory_recall::reset(root);
    let mut hits = global_session_memory(root, author);
    match MemoryEngine::open(root, author) {
        Ok(mem) => match mem.session_context(450) {
            Ok(repo) if !repo.is_empty() || !hits.is_empty() => {
                hits.splice(0..0, repo);
                messages.push(InboxMessage::new(
                    "anvil-memory",
                    MessageLevel::Info,
                    memory_recall::digest(&hits),
                    None,
                ));
            }
            Ok(_) => {}
            Err(err) => error_log::log_hook_error(root, "session-start:mem-context", &err),
        },
        Err(err) => error_log::log_hook_error(root, "session-start:mem-open", &err),
    }
}

/// What the user's global memory holds about this machine and person (installed tools,
/// preferences), so a session in one repository knows what another one set up.
fn global_session_memory(root: &Path, author: &str) -> Vec<anvil_memory::SearchHit> {
    let config = AnvilConfig::load_or_default(root).unwrap_or_default();
    match MemoryEngine::open_global_existing_in(author, root, &config).and_then(|engine| {
        match engine {
            Some(engine) => engine.session_context(200),
            None => Ok(Vec::new()),
        }
    }) {
        Ok(hits) => hits,
        Err(err) => {
            error_log::log_hook_error(root, "session-start:global-memory", &err);
            Vec::new()
        }
    }
}

pub(super) fn append_session_graph(root: &Path, messages: &mut Vec<InboxMessage>) {
    let bin_path = store::default_bin_path(root);
    if !bin_path.is_file() {
        return;
    }
    match store::read_header(&bin_path) {
        Ok(header) => {
            let msg =
                format!("Graph ready ({} nodes, {} edges)", header.live_nodes, header.live_edges);
            messages.push(InboxMessage::new("anvil-graph", MessageLevel::Info, msg, None));
        }
        Err(err) => error_log::log_hook_error(root, "session-start:graph-header", &err),
    }
}

/// States the configured architecture to the agent, one line per style.
pub(super) fn append_session_architecture(config: &AnvilConfig, messages: &mut Vec<InboxMessage>) {
    for line in anvil_core::config::architecture::guidance::architecture_lines(config) {
        messages.push(InboxMessage::new("anvil-architecture", MessageLevel::Info, line, None));
    }
}

pub(super) fn append_session_task_context(root: &Path, messages: &mut Vec<InboxMessage>) {
    match anvil_tasks::build_resume_brief(root, None) {
        Ok(Some(brief)) => {
            messages.push(InboxMessage::new(
                "anvil-tasks",
                MessageLevel::Warning,
                format_resume_inbox_msg(&brief),
                None,
            ));
            return;
        }
        Ok(None) => {}
        Err(err) => error_log::log_hook_error(root, "session-start:resume-brief", &err),
    }
    match anvil_tasks::consolidate_repo_tasks(root) {
        Ok(consolidated) => {
            let queued: Vec<_> = consolidated
                .tasks
                .iter()
                .filter(|t| t.status == anvil_tasks::TaskStatus::NotStarted)
                .collect();
            if let Some(next) = queued.first() {
                let msg = format!(
                    "Queued tasks: {} not_started (next: {} {}). Work STRICTLY one task at a time (complete start -> code -> checkpoint update -> verify -> done on one task before starting the next).",
                    queued.len(),
                    next.task_id,
                    next.request
                );
                messages.push(InboxMessage::new("anvil-tasks", MessageLevel::Info, msg, None));
            } else if let Some(latest) = consolidated.tasks.last() {
                let msg = format!("Latest task {}: {}", latest.task_id, latest.request);
                messages.push(InboxMessage::new("anvil-tasks", MessageLevel::Info, msg, None));
            }
        }
        Err(err) => error_log::log_hook_error(root, "session-start:tasks", &err),
    }
}

pub(super) fn format_resume_inbox_msg(brief: &anvil_tasks::TaskResumeBrief) -> String {
    let mut parts = vec![format!(
        "RESUME interrupted task {} [{}] \"{}\" ({})",
        brief.task_id, brief.status, brief.title, brief.progress_file
    )];
    if !brief.summary.is_empty() {
        parts.push(format!("Last: {}", brief.summary));
    }
    if !brief.next_steps.is_empty() {
        parts.push(format!("Next: {}", brief.next_steps.join("; ")));
    }
    if !brief.touched_files.is_empty() {
        parts.push(format!("Touched: {}", brief.touched_files.join(", ")));
    }
    if let Some(cmd) = brief.last_command.as_deref() {
        let status = match brief.last_command_passed {
            Some(true) => "PASS",
            Some(false) => "FAIL",
            None => "UNKNOWN",
        };
        parts.push(format!("LastCmd: [{status}] {cmd}"));
    }
    parts.push(
        "Run `task_resume` / `anvil tasks resume` before restarting from scratch.".to_owned(),
    );
    parts.join(" | ")
}
