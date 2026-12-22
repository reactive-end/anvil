//! PreToolUse and PostToolUse: guards before a tool runs; after a read or edit, the memories linked
//! to the file, and after an edit, graph and inbox updates.

use super::*;

pub(super) fn run_pre_tool_guards(
    root: &Path,
    config: &AnvilConfig,
    input: &NormalizedHookInput,
) -> Option<HookOutcome> {
    anvil_hooks::canary::check_call(root, input)
        .or_else(|| security_guard::check_security_guard(root, &config.security_guard, input))
        .or_else(|| anvil_hooks::isolation::check_isolation(root, config, input))
        .or_else(|| search_guard::check_search_guard(root, config, input))
        .or_else(|| token_guard::check_read_token_guard(root, config, input))
        .or_else(|| token_guard_shell::check_shell_token_guard(root, config, input))
}

/// With Circuit Breaker OPEN, only reading, inspecting, and escalating run; `None` when the
/// circuit is closed (or the call may run).
fn circuit_open_outcome(
    root: &Path,
    config: &AnvilConfig,
    input: &NormalizedHookInput,
) -> Option<HookOutcome> {
    let cmd_field = extract_command_field(input.tool_input.as_ref());
    if root.join(".harness").is_dir() {
        match CircuitBreaker::new(root, config.circuit_breaker_limit).status() {
            Ok(st) if st.is_open() => {
                let is_status = cmd_field.is_some_and(|(_, cmd)| {
                    is_circuit_status_command(cmd) || is_inspection_command(cmd)
                });
                let is_reset = cmd_field.is_some_and(|(_, cmd)| is_circuit_reset_command(cmd));
                if is_read_only_tool(input.tool_name.as_deref()) || is_status {
                    return Some(
                        run_pre_tool_guards(root, config, input).unwrap_or_else(HookOutcome::allow),
                    );
                }
                if is_reset {
                    return Some(HookOutcome::ask(format!(
                        "Circuit Breaker is OPEN ({} identical failures) — confirm before running `anvil circuit reset`.",
                        st.consecutive_failures
                    )));
                }
                let tool = input.tool_name.as_deref().unwrap_or("tool");
                return Some(HookOutcome::deny(format!(
                    "Circuit Breaker OPEN ({} identical failures) — blocked `{tool}`. Inspect with Read, `search`, the graph tools, or `git status|diff|log`; ask the user (AskUserQuestion), mark the task blocked (`task_update`), or report an Anvil defect (`issue_report`). `anvil circuit status` shows the failures; `anvil circuit reset` asks the user before it reopens work.",
                    st.consecutive_failures
                )));
            }
            Ok(_) => {}
            Err(err) => error_log::log_hook_error(root, "pre-tool-use:circuit", &err),
        }
    }
    None
}

pub(super) fn handle_pre_tool_use(
    root: &Path,
    config: &AnvilConfig,
    input: &NormalizedHookInput,
    adapter: AdapterKind,
) -> HookOutcome {
    let cmd_field = extract_command_field(input.tool_input.as_ref());
    if let Some(outcome) = circuit_open_outcome(root, config, input) {
        return outcome;
    }
    // An `anvil agy run` session has no agent id: its scope comes from the environment instead.
    if adapter == AdapterKind::Antigravity
        && let Some(scope) = roles::agy_scope()
        && let Some(denied) = roles::check_agy_executor(root, input, &scope)
    {
        return denied;
    }
    // Roles rely on Claude Code's agent_id; other adapters never send one and would all read as orchestrator.
    if adapter == AdapterKind::ClaudeCode
        && let Some(role_outcome) =
            roles::check_roles(root, input).or_else(|| roles::check_mode_off(root, input))
    {
        return role_outcome;
    }
    if let Some(guard_outcome) = run_pre_tool_guards(root, config, input) {
        return guard_outcome;
    }
    if let Some((key, cmd)) = cmd_field {
        if security_guard::bypasses_git_hooks(cmd) {
            return HookOutcome::deny(
                "Forbidden `--no-verify` bypass flag detected (git hooks must run).",
            );
        }
        if let Some(refused) = anvil_hooks::commit_intent::check_commit_intent(root, config, input)
        {
            return refused;
        }
        let wrapped = format!("anvil run -- {cmd}");
        if should_wrap_with_anvil_run(cmd)
            && keeps_permission(root, adapter, cmd, &wrapped)
            && let Some(mut obj) = input.tool_input.as_ref().and_then(Value::as_object).cloned()
        {
            obj.insert(key.to_owned(), Value::String(wrapped));
            return HookOutcome::overwrite(
                Value::Object(obj),
                Some("Wrapped command with `anvil run`".to_owned()),
            );
        }
    }
    // A call that only reads a database runs without Claude Code's own prompt; writes asked above.
    if adapter == AdapterKind::ClaudeCode
        && !config.security_guard.prompt_database_reads
        && let Some(reason) = anvil_hooks::db_reads::read_only_reason(root, input)
    {
        return HookOutcome::approve(reason);
    }
    HookOutcome::allow()
}

/// Claude Code checks its permission rules against the rewritten command: wrapping is only safe
/// when the rules decide the same for both, so no allow rule stops matching and no ask or deny
/// rule is stepped around.
fn keeps_permission(root: &Path, adapter: AdapterKind, original: &str, wrapped: &str) -> bool {
    if adapter != AdapterKind::ClaudeCode {
        return true;
    }
    let rules = anvil_adapters::claude_code::permissions::BashRules::load(root);
    let decision = rules.decide(original);
    decision != anvil_adapters::claude_code::permissions::Decision::Deny
        && decision != anvil_adapters::claude_code::permissions::Decision::Ask
        && rules.decide(wrapped) == decision
}

pub(super) fn handle_post_tool_use(
    root: &Path,
    config: &AnvilConfig,
    input: &NormalizedHookInput,
) -> HookOutcome {
    if anvil_hooks::commit_intent::runs_commit(input) {
        note_commit(root, config, input);
    }
    if !root.join(".harness").is_dir() {
        return HookOutcome::allow();
    }
    let mut messages = Vec::new();
    let in_repo = extract_target_file_path(input.tool_input.as_ref(), root)
        .is_some_and(|abs| is_within_root(root, &abs));
    let opens_file = is_mutating_file_tool(input.tool_name.as_deref())
        || token_guard::is_file_read_tool(input.tool_name.as_deref());
    if opens_file
        && in_repo
        && let Some(rel) = extract_rel_file(root, input.tool_input.as_ref())
    {
        messages.extend(memory_recall::on_file_opened(root, input, &rel));
    }
    for rel in files_read_indirectly(root, input) {
        messages.extend(memory_recall::on_file_opened(root, input, &rel));
    }
    if is_mutating_file_tool(input.tool_name.as_deref())
        && in_repo
        && let Some(rel) = extract_rel_file(root, input.tool_input.as_ref())
    {
        // Gitignored files (sandboxes, build output) are scratch work, not a change to decide on.
        if !anvil_tasks::is_git_ignored(root, &rel) {
            task_auto::mark_turn_edit(root);
            messages.extend(docs_watch::on_edit(root, config, &rel));
        }
        collect_post_tool_messages(root, &rel, config, &mut messages);
        update_graph_after_edit(root, &rel, config);
        match MemoryEngine::open_without_sync(root, "hook") {
            Ok(mut mem) => {
                if let Err(err) = mem.mark_files_changed(std::slice::from_ref(&rel)) {
                    error_log::log_hook_error(root, "post-tool-use:mem-mark-changed", &err);
                }
            }
            Err(err) => error_log::log_hook_error(root, "post-tool-use:mem-open", &err),
        }
        match anvil_tasks::record_session_edit(root, &rel) {
            Ok(true) => {
                messages.push(InboxMessage::new(
                    "anvil-tasks",
                    MessageLevel::Info,
                    "Edits tracked with no active in_progress task. Work strictly 1 task at a time: call `task_start`/`anvil tasks start <ID|title>` first, checkpoint with `task_update` after code edits (before tests), and close with `task_done` — or `task_skip` for trivial tweaks.".to_owned(),
                    None,
                ));
            }
            Ok(false) => {}
            Err(err) => error_log::log_hook_error(root, "post-tool-use:task-session-edit", &err),
        }
    }
    update_circuit_from_output(root, config, input, &mut messages);
    messages.extend(machine_install_note(input));
    messages.extend(anvil_hooks::canary::check_result(root, input));
    let mut outcome = HookOutcome::with_messages(messages);
    outcome.updated_tool_output = shortened_shell_output(root, config, input);
    outcome
}

/// The commit may belong to a subrepo (`cd api && git commit`): each one keeps its own window, and
/// looks up which commits are its own.
fn note_commit(root: &Path, config: &AnvilConfig, input: &NormalizedHookInput) {
    let session = input.session_id.as_deref();
    docs_gate::note_commit(root, session);
    for rel in collect_subrepo_stop_paths(root, config) {
        docs_gate::note_commit(&root.join(rel), session);
    }
}

/// Most files one call recalls memories for, so a wide outline does not flood the context.
const MAX_RECALL_FILES: usize = 5;
/// Programs that print a file's contents into the context.
const SHELL_READERS: &[&str] =
    &["cat", "type", "get-content", "gc", "bat", "less", "more", "nl", "head", "tail", "sed"];

/// Repository files a call read without the Read tool: a shell reader (`cat`, `head`, `sed -n`)
/// or a graph tool's answer (`graph_read_symbol`, `graph_outline`, `context_pack`).
fn files_read_indirectly(root: &Path, input: &NormalizedHookInput) -> Vec<String> {
    let mut files = Vec::new();
    let tool = payload::strip_tool_namespace(input.tool_name.as_deref()).unwrap_or_default();
    if matches!(tool, "graph_read_symbol" | "graph_outline" | "context_pack") {
        if let Some(output) = &input.tool_output {
            collect_file_fields(output, &mut files);
        }
    } else if let Some((_, cmd)) = extract_command_field(input.tool_input.as_ref()) {
        let cwd = input.cwd.as_deref().map_or_else(|| root.to_path_buf(), std::path::PathBuf::from);
        let expansion = shell::expand::expand(cmd);
        for (dir, inv) in shell::dirs::with_dirs(&cwd, &expansion.invocations) {
            if !SHELL_READERS.contains(&inv.name.as_str()) || inv.captured_out {
                continue;
            }
            for operand in inv.args.iter().filter(|a| !a.starts_with('-')) {
                let abs = shell::dirs::resolve(&dir, operand);
                if abs.is_file() && is_within_root(root, &abs) {
                    let path = serde_json::json!({ "file_path": abs.to_string_lossy() });
                    files.extend(extract_rel_file(root, Some(&path)));
                }
            }
        }
    }
    files.sort();
    files.dedup();
    files.truncate(MAX_RECALL_FILES);
    files
}

/// The `file` fields anywhere in a tool's answer, including JSON carried as text (MCP content).
fn collect_file_fields(value: &serde_json::Value, out: &mut Vec<String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, item) in map {
                match item {
                    serde_json::Value::String(file) if key == "file" => out.push(file.clone()),
                    other => collect_file_fields(other, out),
                }
            }
        }
        serde_json::Value::Array(items) => items.iter().for_each(|i| collect_file_fields(i, out)),
        serde_json::Value::String(text) if text.trim_start().starts_with('{') => {
            if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(text) {
                collect_file_fields(&parsed, out);
            }
        }
        _ => {}
    }
}

/// After a tool was installed for the whole machine, reminds the agent to keep the fact in the
/// user's global memory, where every repository finds it.
fn machine_install_note(input: &NormalizedHookInput) -> Option<InboxMessage> {
    let (_, cmd) = extract_command_field(input.tool_input.as_ref())?;
    let passed = input
        .tool_output
        .as_ref()
        .and_then(|out| out.get("exitCode").or_else(|| out.get("exit_code")))
        .and_then(serde_json::Value::as_i64)
        == Some(0);
    (passed && is_machine_install_command(cmd)).then(|| {
        InboxMessage::new(
            "anvil-memory",
            MessageLevel::Info,
            "This installed a tool for the whole machine: save what you installed, where, and how to call it with `mem_save` and `scope: \"global\"`, so every repository knows it is there (and `mem_search` before installing the next one).".to_owned(),
            None,
        )
    })
}

pub(super) fn update_graph_after_edit(root: &Path, rel: &str, config: &AnvilConfig) {
    let updated_via_daemon = matches!(
        try_request(root, DaemonRequest::UpdateFile { rel_path: rel.to_owned() }),
        Some(DaemonResponse::Updated { .. })
    );
    if updated_via_daemon {
        return;
    }
    let bin_path = store::default_bin_path(root);
    if !bin_path.is_file() {
        return;
    }
    let lock_path = root.join(".harness/.state/graph.lock");
    if let Err(err) = with_file_lock(&lock_path, anvil_core::fs_util::STATE_LOCK_TIMEOUT_MS, || {
        let mut graph = store::load_binary(&bin_path)?;
        if update_file(&mut graph, root, rel, config)? {
            store::save_binary(&graph, &bin_path)?;
        }
        Ok(())
    }) {
        error_log::log_hook_error(root, "post-tool-use:graph-update", &err);
    }
}
