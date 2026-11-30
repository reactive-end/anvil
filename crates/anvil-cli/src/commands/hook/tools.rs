//! PreToolUse and PostToolUse: guards before a tool runs; after a read or edit, the memories linked
//! to the file, and after an edit, graph and inbox updates.

use super::*;

pub(super) fn run_pre_tool_guards(
    root: &Path,
    config: &AnvilConfig,
    input: &NormalizedHookInput,
) -> Option<HookOutcome> {
    security_guard::check_security_guard(root, &config.security_guard, input)
        .or_else(|| search_guard::check_search_guard(root, config, input))
        .or_else(|| token_guard::check_read_token_guard(root, config, input))
        .or_else(|| token_guard_shell::check_shell_token_guard(root, config, input))
}

pub(super) fn handle_pre_tool_use(
    root: &Path,
    config: &AnvilConfig,
    input: &NormalizedHookInput,
    adapter: AdapterKind,
) -> HookOutcome {
    let cmd_field = extract_command_field(input.tool_input.as_ref());
    if root.join(".harness").is_dir() {
        match CircuitBreaker::new(root, config.circuit_breaker_limit).status() {
            Ok(st) if st.is_open() => {
                let is_status = cmd_field.is_some_and(|(_, cmd)| is_circuit_status_command(cmd));
                let is_reset = cmd_field.is_some_and(|(_, cmd)| is_circuit_reset_command(cmd));
                if is_read_only_tool(input.tool_name.as_deref()) || is_status {
                    return run_pre_tool_guards(root, config, input)
                        .unwrap_or_else(HookOutcome::allow);
                }
                if is_reset {
                    return HookOutcome::ask(format!(
                        "Circuit Breaker is OPEN ({} identical failures) — confirm before running `anvil circuit reset`.",
                        st.consecutive_failures
                    ));
                }
                let tool = input.tool_name.as_deref().unwrap_or("tool");
                return HookOutcome::deny(format!(
                    "Circuit Breaker OPEN ({} identical failures) — blocked `{tool}`. Run `anvil circuit reset` after fixing.",
                    st.consecutive_failures
                ));
            }
            Ok(_) => {}
            Err(err) => error_log::log_hook_error(root, "pre-tool-use:circuit", &err),
        }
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
        if should_wrap_with_anvil_run(cmd)
            && let Some(mut obj) = input.tool_input.as_ref().and_then(Value::as_object).cloned()
        {
            obj.insert(key.to_owned(), Value::String(format!("anvil run -- {cmd}")));
            return HookOutcome::overwrite(
                Value::Object(obj),
                Some("Wrapped command with `anvil run`".to_owned()),
            );
        }
    }
    HookOutcome::allow()
}

pub(super) fn handle_post_tool_use(
    root: &Path,
    config: &AnvilConfig,
    input: &NormalizedHookInput,
) -> HookOutcome {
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
    HookOutcome::with_messages(messages)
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
