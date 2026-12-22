//! MCP lifecycle routing, tool schemas, and tool call dispatch.

use serde_json::{Value, json};

use crate::McpServer;
use crate::protocol::{self, Era};
use crate::skills;
use crate::tasks;
use crate::tools_check::check_job;
use crate::tools_codemode::call_code_exec;
use crate::tools_graph::call_graph_tool;
use crate::tools_memory::call_memory_tool;
use crate::tools_review::{call_review_approve, call_review_log, call_review_packet};
use crate::tools_search::call_search_tool;
use crate::tools_tasks::call_task_tool;
use crate::transport::{
    INTERNAL_ERROR, INVALID_PARAMS, JsonRpcRequest, JsonRpcResponse, METHOD_NOT_FOUND,
};

/// Sent to every client on `initialize` and `server/discover`: the order in which to look things up.
pub const SERVER_INSTRUCTIONS: &str = "Look things up in this order: 1) the code graph: start with `search` (it also checks the docs), or `graph_query` / `graph_outline` / `graph_read_symbol`; 2) the living docs: `.harness/docs/<project>/` concepts (read the concept, not the code it describes); 3) the code itself: `grep` with a narrow pattern, only when the first two do not answer. Read symbols (`graph_read_symbol`), not whole files. Brief a subagent with `context_pack`; chain several reads in one call with `code_exec`. When Anvil itself misbehaves (a rule flags valid code, a guard blocks a legitimate step), report it with `issue_report`.";

/// Dispatches an incoming MCP JSON-RPC 2.0 request or notification.
pub fn dispatch(server: &mut McpServer, req: &JsonRpcRequest) -> Option<JsonRpcResponse> {
    let Some(id) = req.id.clone() else {
        if req.method == "notifications/initialized" || req.method == "initialized" {
            server.mark_initialized();
        }
        return None;
    };
    let era = match protocol::request_era(&id, req.params.as_ref()) {
        Ok(era) => era,
        Err(resp) => return Some(*resp),
    };

    let resp = match req.method.as_str() {
        "initialize" => {
            server.mark_initialized();
            let requested = req
                .params
                .as_ref()
                .and_then(|p| p.get("protocolVersion"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            JsonRpcResponse::ok(id, initialize_result(requested))
        }
        "server/discover" => {
            JsonRpcResponse::ok(id, protocol::discover_result(SERVER_INSTRUCTIONS))
        }
        "ping" => JsonRpcResponse::ok(id, protocol::finish_result(era, json!({}))),
        "tools/list" => {
            JsonRpcResponse::ok(id, protocol::tools_list_result(era, tool_definitions()))
        }
        "tools/call" => dispatch_tool_call(server, id, req.params.as_ref(), era),
        "tasks/get" | "tasks/update" | "tasks/cancel" if era.is_modern() => {
            dispatch_task(server, id, &req.method, req.params.as_ref())
        }
        other => skills::dispatch(server.repo_root(), &id, other, req.params.as_ref(), era)
            .unwrap_or_else(|| {
                JsonRpcResponse::err(id, METHOD_NOT_FOUND, format!("unknown method: {other}"))
            }),
    };
    Some(resp)
}

/// `tasks/get`, `tasks/update` and `tasks/cancel` for the tasks this process started.
fn dispatch_task(
    server: &mut McpServer,
    id: Value,
    method: &str,
    params: Option<&Value>,
) -> JsonRpcResponse {
    let Some(task_id) = params.and_then(|p| p.get("taskId")).and_then(Value::as_str) else {
        return JsonRpcResponse::err(id, INVALID_PARAMS, format!("{method} requires `taskId`"));
    };
    let root = server.repo_root().to_path_buf();
    let known = match method {
        "tasks/get" => match server.tasks_mut().get(&root, task_id) {
            Some(task) => {
                return JsonRpcResponse::ok(
                    id,
                    protocol::finish_result(Era::Modern { tasks: true }, task),
                );
            }
            None => false,
        },
        "tasks/cancel" => server.tasks_mut().cancel(task_id),
        // Anvil's tasks never ask for input, so there is nothing to update.
        _ => server.tasks_mut().get(&root, task_id).is_some(),
    };
    if known {
        JsonRpcResponse::ok(id, json!({ "resultType": "complete" }))
    } else {
        JsonRpcResponse::err(id, INVALID_PARAMS, format!("unknown task: {task_id}"))
    }
}

fn initialize_result(requested_version: Option<&str>) -> Value {
    json!({
        "protocolVersion": protocol::negotiate_legacy(requested_version),
        "capabilities": protocol::capabilities(Era::Legacy),
        "instructions": SERVER_INSTRUCTIONS,
        "serverInfo": protocol::server_info()
    })
}

fn dispatch_tool_call(
    server: &mut McpServer,
    id: Value,
    params: Option<&Value>,
    era: Era,
) -> JsonRpcResponse {
    let Some(params_val) = params else {
        return JsonRpcResponse::err(id, INVALID_PARAMS, "tools/call requires params");
    };
    let Some(name) = params_val.get("name").and_then(Value::as_str) else {
        return JsonRpcResponse::err(id, INVALID_PARAMS, "tools/call requires string `name`");
    };
    let empty_args = json!({});
    let args = params_val.get("arguments").unwrap_or(&empty_args);

    if name == "check" {
        return JsonRpcResponse::ok(
            id,
            protocol::finish_result(era, call_check(server, args, era)),
        );
    }
    let outcome = if name == "code_exec" {
        call_code_exec(server, args)
    } else if name == "context_pack" || name.starts_with("graph_") {
        call_graph_tool(server, name, args)
    } else if name == "grep" || name == "search" {
        call_search_tool(server, name, args)
    } else if name == "review_log" {
        call_review_log(server, args)
    } else if name == "review_packet" {
        call_review_packet(server, args)
    } else if name == "review_approve" {
        call_review_approve(server, args)
    } else if name.starts_with("mem_") {
        call_memory_tool(server, name, args)
    } else if name.starts_with("task_") {
        call_task_tool(server, name, args)
    } else if name == "issue_report" {
        crate::tools_issue::handle_issue_report(server, args)
    } else {
        return JsonRpcResponse::err(id, METHOD_NOT_FOUND, format!("unknown tool: {name}"));
    };

    match outcome {
        Ok(payload) => match serde_json::to_string(&payload) {
            Ok(text) => {
                JsonRpcResponse::ok(id, protocol::finish_result(era, tool_text_result(text, false)))
            }
            Err(err) => JsonRpcResponse::err(id, INTERNAL_ERROR, err.to_string()),
        },
        Err(err) => JsonRpcResponse::ok(
            id,
            protocol::finish_result(era, tool_text_result(format!("{err:#}"), true)),
        ),
    }
}

/// `check`: a task when the client takes tasks, else the finished result.
fn call_check(server: &mut McpServer, args: &Value, era: Era) -> Value {
    let root = server.repo_root().to_path_buf();
    let outcome = check_job(args).and_then(|job| {
        if era == (Era::Modern { tasks: true }) {
            server.tasks_mut().start(&root, job)
        } else {
            tasks::run_now(&root, &job)
        }
    });
    outcome.unwrap_or_else(|err| tool_text_result(format!("{err:#}"), true))
}

pub use crate::schemas::tool_definitions;

fn tool_text_result(text: String, is_error: bool) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": is_error,
    })
}
