//! Stop: circuit breaker, subrepo, Tier 0, task, and backend database gates before a turn ends.

use super::*;

/// Where in the turn a `Stop` comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StopCall {
    /// The agent wants to finish.
    First,
    /// The agent wants to finish after a gate already held it. The gates do not run again (the
    /// loop guard); only the docs gate does, which asks for each thing once.
    Continuation,
    /// The turn has not really ended.
    Unfinished,
}

impl StopCall {
    pub(super) fn of(raw_json: &str) -> Self {
        if payload::is_unfinished_stop(raw_json) {
            Self::Unfinished
        } else if payload::is_continuation_active(raw_json) {
            Self::Continuation
        } else {
            Self::First
        }
    }
}

pub(super) fn handle_stop(
    root: &Path,
    config: &AnvilConfig,
    input: &NormalizedHookInput,
    call: StopCall,
    adapter: AdapterKind,
) -> HookOutcome {
    // The reports this turn made are filed now, whether or not a gate keeps the turn going.
    crate::commands::issue::after_turn();
    let lang = Lang::detect(config);
    match call {
        StopCall::Unfinished => return HookOutcome::allow(),
        StopCall::Continuation => {
            return hold_for_docs(root, config, input, lang).unwrap_or_else(HookOutcome::allow);
        }
        StopCall::First => {}
    }
    let agy_run = adapter == AdapterKind::Antigravity && roles::agy_scope().is_some();
    let has_root_harness = root.join(".harness").is_dir();
    if has_root_harness {
        task_auto::refresh_tasks_json_if_changed(root);
        if let Some(open) = open_circuit(root, config, lang) {
            return open;
        }
    }
    if let Some(sub_block) = check_subrepo_stop_gates(root, config, input, lang, agy_run) {
        return sub_block;
    }
    if !has_root_harness {
        return hold_for_docs(root, config, input, lang).unwrap_or_else(HookOutcome::allow);
    }
    let changed = files_to_gate(root, input);
    if changed.is_empty() {
        // Nothing is left to check, but work committed during the turn may lack its document.
        return hold_for_docs(root, config, input, lang).unwrap_or_else(HookOutcome::allow);
    }
    let errs = collect_changed_gate_errors(root, &changed, config);
    if !errs.is_empty() {
        return HookOutcome::block_stop(texts::gate_failed(lang, None, &errs));
    }
    if agy_run {
        // An `anvil agy run` executor: the orchestrator owns tasks, reviews, and advisories.
        return HookOutcome::allow();
    }
    let executors_running = has_running_executors(root, input);
    if let Some(block) =
        task_auto::check_pending_task_summary(root, &changed, lang, executors_running)
    {
        return block;
    }
    if let Some(block) = backend_db::stop_block(root, config, &changed, lang) {
        return block;
    }
    if let Some(block) = hold_for_docs(root, config, input, lang) {
        return block;
    }
    let mut messages = Vec::new();
    if executors_running {
        messages.extend(task_auto::executor_running_advisory(root));
    }
    append_stop_advisories(root, config, &changed, lang, &mut messages);
    if adapter == AdapterKind::ClaudeCode {
        queue_for_agent(root, &messages);
    }
    task_auto::mark_stop_completed(root);
    HookOutcome::with_messages(messages)
}

/// An open circuit breaker ends the turn with a message for the person, before any gate.
fn open_circuit(root: &Path, config: &AnvilConfig, lang: Lang) -> Option<HookOutcome> {
    match CircuitBreaker::new(root, config.circuit_breaker_limit).status() {
        Ok(st) if st.is_open() => Some(HookOutcome::with_messages(vec![InboxMessage::new(
            "circuit-breaker",
            MessageLevel::Error,
            texts::circuit_open(lang, None),
            None,
        )])),
        Ok(_) => None,
        Err(err) => {
            error_log::log_hook_error(root, "stop:circuit", &err);
            None
        }
    }
}

/// The docs gate for the repository and its subrepos.
fn hold_for_docs(
    root: &Path,
    config: &AnvilConfig,
    input: &NormalizedHookInput,
    lang: Lang,
) -> Option<HookOutcome> {
    if !docs_are_due(root, input) {
        return None;
    }
    let subrepos = collect_subrepo_stop_paths(root, config);
    hold_repo_for_docs(root, config, input, lang, None).or_else(|| {
        subrepos.iter().find_map(|rel| {
            let dir = root.join(rel);
            let own = AnvilConfig::load_or_default(&dir).unwrap_or_else(|_| config.clone());
            hold_repo_for_docs(&dir, &own, input, lang, Some(rel))
        })
    })
}

/// `false` for an `anvil agy run` executor (its orchestrator owns the docs) and while the
/// session's executors are still at work.
fn docs_are_due(root: &Path, input: &NormalizedHookInput) -> bool {
    roles::agy_scope().is_none() && !has_running_executors(root, input)
}

fn has_running_executors(root: &Path, input: &NormalizedHookInput) -> bool {
    orchestrator_mode::is_enabled(root)
        && executors::any_running(input.transcript_path.as_deref(), input.session_id.as_deref())
}

/// The docs gate of one repository. An open circuit breaker would refuse the edits it asks for.
fn hold_repo_for_docs(
    dir: &Path,
    config: &AnvilConfig,
    input: &NormalizedHookInput,
    lang: Lang,
    place: Option<&str>,
) -> Option<HookOutcome> {
    if !dir.join(".harness").is_dir() {
        return None;
    }
    let breaker = CircuitBreaker::new(dir, config.circuit_breaker_limit);
    if breaker.status().is_ok_and(|st| st.is_open()) {
        return None;
    }
    // Not only this turn's files: a task parked earlier may close in a turn without edits.
    docs_gate::stop_block(dir, config, input, &session_changes(dir, input), lang, place)
}

/// Sources of end-of-turn advisories that ask the agent to do something.
const AGENT_ADVISORIES: &[&str] = &["anvil-docs", "tier2:qa"];

/// Claude Code shows a turn-ending `Stop` message to the user only: the advisories that ask the
/// agent to act also wait in the inbox, which the next prompt or tool call hands to the agent.
fn queue_for_agent(root: &Path, messages: &[InboxMessage]) {
    let for_agent: Vec<InboxMessage> = messages
        .iter()
        .filter(|m| AGENT_ADVISORIES.contains(&m.source.as_str()))
        .cloned()
        .collect();
    if !for_agent.is_empty()
        && let Err(err) = anvil_adapters::inbox::push_messages(root, &for_agent)
    {
        error_log::log_hook_error(root, "stop:queue-advisories", &err);
    }
}

pub(super) fn append_stop_advisories(
    root: &Path,
    config: &AnvilConfig,
    changed: &[String],
    lang: Lang,
    messages: &mut Vec<InboxMessage>,
) {
    if let Some(blast) = resolve_stop_blast(root, config, changed)
        && !blast.impacted_files.is_empty()
    {
        let msg = texts::impact(lang, blast.impacted_files.len(), blast.related_tests.len());
        messages.push(InboxMessage::new("tier1:impact", MessageLevel::Info, msg, None));
    }
    messages.extend(docs_watch::stop_advisory(root, config));
    let classified =
        classify_files(&changed.iter().map(ChangedFile::from_path).collect::<Vec<_>>());
    if classified.needs_visual_qa && !is_visual_qa_skipped(root, config) {
        messages.push(InboxMessage::new(
            "tier2:qa",
            MessageLevel::Warning,
            texts::ui_changed(lang),
            None,
        ));
    }
}

pub(super) fn is_visual_qa_skipped(root: &Path, config: &AnvilConfig) -> bool {
    match anvil_qa::QaEngine::new(root).detect_platform(config) {
        anvil_qa::model::UiPlatform::Web => config.qa_driver.web == WebQaDriver::Skip,
        anvil_qa::model::UiPlatform::Mobile => config.qa_driver.mobile == MobileQaDriver::Skip,
        anvil_qa::model::UiPlatform::Both => {
            config.qa_driver.web == WebQaDriver::Skip
                && config.qa_driver.mobile == MobileQaDriver::Skip
        }
        anvil_qa::model::UiPlatform::None => false,
    }
}

pub(super) fn resolve_stop_blast(
    root: &Path,
    config: &AnvilConfig,
    changed: &[String],
) -> Option<anvil_graph::impact::BlastRadiusReport> {
    if let Some(DaemonResponse::BlastResult { report }) =
        try_request(root, DaemonRequest::BlastRadius { files: changed.to_vec(), depth: 2 })
    {
        return Some(report);
    }
    match CodeGraphEngine::load_cached(root, config.clone()) {
        Ok(engine) => Some(engine.blast_radius(changed, 2)),
        Err(err) => {
            error_log::log_hook_error(root, "stop:graph-load", &err);
            None
        }
    }
}

pub(super) fn collect_umbrella_inbox_outcome(root: &Path) -> HookOutcome {
    let mut messages = Vec::new();
    for sub in discover_umbrella_subrepos(root) {
        if let Ok(drained) = anvil_adapters::inbox::drain_inbox(&sub.abs_path) {
            messages.extend(drained);
        }
    }
    HookOutcome::with_messages(messages)
}

pub(super) fn check_subrepo_stop_gates(
    root: &Path,
    config: &AnvilConfig,
    input: &NormalizedHookInput,
    lang: Lang,
    agy_run: bool,
) -> Option<HookOutcome> {
    let sub_paths = collect_subrepo_stop_paths(root, config);
    if sub_paths.is_empty() {
        return None;
    }
    let root_has_git = root.join(".git").exists();
    for rel_sub in sub_paths {
        let sub_dir = root.join(&rel_sub);
        if !sub_dir.join(".harness").is_dir() || (root_has_git && !sub_dir.join(".git").exists()) {
            continue;
        }
        task_auto::refresh_tasks_json_if_changed(&sub_dir);
        let sub_cfg = AnvilConfig::load_or_default(&sub_dir).unwrap_or_else(|_| config.clone());
        if let Ok(st) = CircuitBreaker::new(&sub_dir, sub_cfg.circuit_breaker_limit).status()
            && st.is_open()
        {
            let msg = texts::circuit_open(lang, Some(&rel_sub));
            return Some(HookOutcome::with_messages(vec![InboxMessage::new(
                "circuit-breaker",
                MessageLevel::Error,
                msg,
                None,
            )]));
        }
        let sub_changed = files_to_gate(&sub_dir, input);
        if sub_changed.is_empty() {
            continue;
        }
        let errs = collect_changed_gate_errors(&sub_dir, &sub_changed, &sub_cfg);
        if !errs.is_empty() {
            return Some(HookOutcome::block_stop(texts::gate_failed(lang, Some(&rel_sub), &errs)));
        }
        if agy_run {
            // An `anvil agy run` executor: the orchestrator owns tasks.
            continue;
        }
        if let Some(block) =
            task_auto::check_pending_task_summary(&sub_dir, &sub_changed, lang, false)
        {
            return Some(block);
        }
        if docs_are_due(root, input)
            && let Some(block) = hold_repo_for_docs(&sub_dir, &sub_cfg, input, lang, Some(&rel_sub))
        {
            return Some(block);
        }
        task_auto::mark_stop_completed(&sub_dir);
    }
    None
}

pub(super) fn collect_subrepo_stop_paths(root: &Path, config: &AnvilConfig) -> Vec<String> {
    if !config.subrepos.is_empty() {
        return config.subrepos.iter().filter(|s| s.path != ".").map(|s| s.path.clone()).collect();
    }
    if root.join(".harness").is_dir() {
        return Vec::new();
    }
    discover_umbrella_subrepos(root).into_iter().map(|s| s.rel_path).collect()
}
