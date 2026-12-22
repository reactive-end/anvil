use std::fs;
use std::io::Cursor;

use anvil_mcp::McpServer;
use anvil_mcp::transport::{JsonRpcResponse, serve_reader_writer};
use serde_json::{Value, json};
use tempfile::TempDir;

fn setup_sample_repo() -> TempDir {
    let dir = TempDir::new().unwrap();
    let src = dir.path().join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(
        src.join("math.ts"),
        "export function add(a: number, b: number): number {\n  return a + b;\n}\n",
    )
    .unwrap();
    fs::write(src.join("index.ts"), "export { add } from './math';\n").unwrap();
    fs::write(
        src.join("app.ts"),
        "import { add } from './index';\nexport function runApp(): number {\n  return add(1, 2);\n}\n",
    )
    .unwrap();
    dir
}

fn run_session(server: &mut McpServer, requests: &[Value]) -> Vec<JsonRpcResponse> {
    let mut input = String::new();
    for req in requests {
        input.push_str(&serde_json::to_string(req).unwrap());
        input.push('\n');
    }
    let reader = Cursor::new(input.into_bytes());
    let mut out_bytes = Vec::new();
    serve_reader_writer(reader, &mut out_bytes, |req| server.handle_message(req)).unwrap();

    let out_str = String::from_utf8(out_bytes).unwrap();
    out_str
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str::<JsonRpcResponse>(l).unwrap())
        .collect()
}

fn parse_tool_json(resp: &JsonRpcResponse) -> Value {
    let result = resp.result.as_ref().expect("expected ok result");
    assert_eq!(result["isError"], json!(false), "unexpected tool error: {result}");
    let text = result["content"][0]["text"].as_str().unwrap();
    serde_json::from_str(text).unwrap()
}

#[test]
fn mcp_initialize_and_tools_list() {
    let repo = setup_sample_repo();
    let mut server = McpServer::new(repo.path()).unwrap();
    let resps = run_session(
        &mut server,
        &[
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": { "protocolVersion": "2024-11-05" }
            }),
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            json!({ "jsonrpc": "2.0", "id": 2, "method": "ping" }),
            json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list" }),
        ],
    );

    assert_eq!(resps.len(), 3);
    assert!(server.is_initialized());
    assert_eq!(resps[0].result.as_ref().unwrap()["serverInfo"]["name"], "anvil-mcp");
    assert_eq!(resps[1].result, Some(json!({})));

    let tools = resps[2].result.as_ref().unwrap()["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 29);
    assert!(tools.iter().any(|t| t["name"] == "grep"));
    assert!(tools.iter().any(|t| t["name"] == "search"));
    assert!(tools.iter().any(|t| t["name"] == "graph_read_symbol"));
    assert!(tools.iter().any(|t| t["name"] == "context_pack"));
    assert!(tools.iter().any(|t| t["name"] == "code_exec"));
    assert!(tools.iter().any(|t| t["name"] == "graph_outline"));
    assert!(tools.iter().all(|t| t["inputSchema"].is_object()));
}

#[test]
fn mcp_tools_list_includes_full_task_lifecycle_tools() {
    let repo = setup_sample_repo();
    let mut server = McpServer::new(repo.path()).unwrap();
    let resps =
        run_session(&mut server, &[json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })]);
    let tools = resps[0].result.as_ref().unwrap()["tools"].as_array().unwrap();
    assert!(tools.iter().any(|t| t["name"] == "task_start"));
    assert!(tools.iter().any(|t| t["name"] == "task_update"));
    assert!(tools.iter().any(|t| t["name"] == "task_done"));
    assert!(tools.iter().any(|t| t["name"] == "task_resume"));
    assert!(tools.iter().any(|t| t["name"] == "task_record"));
    assert!(tools.iter().any(|t| t["name"] == "task_get"));
    assert!(tools.iter().any(|t| t["name"] == "task_skip"));
}

#[test]
fn only_the_lookup_tools_ask_claude_code_to_load_them_upfront() {
    let repo = setup_sample_repo();
    let mut server = McpServer::new(repo.path()).unwrap();
    let resps =
        run_session(&mut server, &[json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })]);
    let tools = resps[0].result.as_ref().unwrap()["tools"].as_array().unwrap();
    let mut upfront: Vec<&str> = tools
        .iter()
        .filter(|t| t["_meta"]["anthropic/alwaysLoad"] == json!(true))
        .filter_map(|t| t["name"].as_str())
        .collect();
    upfront.sort_unstable();
    assert_eq!(upfront, ["graph_outline", "graph_read_symbol", "search"]);
}

fn call_req(id: i64, name: &str, arguments: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "tools/call",
        "params": { "name": name, "arguments": arguments }
    })
}

#[test]
fn mcp_memory_tools_roundtrip() {
    let repo = setup_sample_repo();
    let mut server = McpServer::new(repo.path()).unwrap();
    let initial = run_session(
        &mut server,
        &[
            call_req(
                1,
                "mem_save",
                json!({
                    "kind": "decision",
                    "title": "Use pure math module",
                    "what": "Keep add pure without side effects",
                    "why": "Deterministic tests and caching",
                    "where": "src/math.ts",
                    "learned": "No IO in math helpers",
                    "related_files": ["src/math.ts"],
                    "related_symbols": ["add"]
                }),
            ),
            call_req(2, "mem_search", json!({ "query": "pure math", "limit": 5 })),
        ],
    );

    let obs_id = parse_tool_json(&initial[0])["observation"]["id"].as_str().unwrap().to_owned();
    assert_eq!(parse_tool_json(&initial[1])["hits"][0]["id"], json!(obs_id));

    let followups = run_session(
        &mut server,
        &[
            call_req(3, "mem_get", json!({ "id": obs_id })),
            call_req(4, "mem_timeline", json!({ "id_or_topic": obs_id })),
            call_req(5, "mem_context", json!({ "max_tokens": 500 })),
        ],
    );
    assert_eq!(parse_tool_json(&followups[0])["found"], json!(true));
    assert!(parse_tool_json(&followups[1])["count"].as_u64().unwrap() >= 1);
    assert!(parse_tool_json(&followups[2])["count"].as_u64().unwrap() >= 1);
}

#[test]
fn mcp_graph_tools_roundtrip() {
    let repo = setup_sample_repo();
    let mut server = McpServer::new(repo.path()).unwrap();
    let resps = run_session(
        &mut server,
        &[
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": { "name": "graph_query", "arguments": { "term": "add", "limit": 5 } }
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/call",
                "params": { "name": "graph_impact", "arguments": { "files": ["src/math.ts"], "depth": 2 } }
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": { "name": "graph_origin", "arguments": { "target": "src/index.ts" } }
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 4,
                "method": "tools/call",
                "params": { "name": "graph_path", "arguments": { "from": "src/app.ts", "to": "src/math.ts" } }
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 5,
                "method": "tools/call",
                "params": { "name": "graph_explain", "arguments": { "target": "src/math.ts" } }
            }),
        ],
    );

    assert!(parse_tool_json(&resps[0])["count"].as_u64().unwrap() >= 1);
    let impact = parse_tool_json(&resps[1]);
    let impacted = impact["blast_radius"]["impacted_files"].as_array().unwrap();
    assert!(impacted.iter().any(|item| item["file"] == "src/app.ts"));
    assert_eq!(parse_tool_json(&resps[2])["origin"]["origin_file"], json!("src/math.ts"));
    assert_eq!(parse_tool_json(&resps[3])["found"], json!(true));
    assert_eq!(parse_tool_json(&resps[4])["found"], json!(true));
}

#[test]
fn mcp_read_symbol_and_outline_roundtrip() {
    let repo = setup_sample_repo();
    fs::write(
        repo.path().join("src/math.ts"),
        "import { something } from './other';\nexport function add(a: number, b: number): number {\n  return a + b;\n}\nexport function multiply(a: number, b: number): number {\n  return a * b;\n}\n",
    )
    .unwrap();
    let mut server = McpServer::new(repo.path()).unwrap();
    let resps = run_session(
        &mut server,
        &[
            call_req(1, "graph_read_symbol", json!({ "symbol": "add", "include_imports": true })),
            call_req(2, "graph_outline", json!({ "target": "src/math.ts", "max_tokens": 1000 })),
        ],
    );

    let sym = parse_tool_json(&resps[0]);
    assert_eq!(sym["found"], json!(true));
    assert_eq!(sym["slice"]["symbol"], json!("add"));
    assert!(sym["slice"]["body"].as_str().unwrap().contains("return a + b"));
    assert!(!sym["slice"]["body"].as_str().unwrap().contains("multiply"));
    assert_eq!(sym["slice"]["imports"][0], json!("import { something } from './other';"));

    let out = parse_tool_json(&resps[1]);
    assert_eq!(out["outline"]["files_total"], json!(1));
    assert_eq!(out["outline"]["files"][0]["file"], json!("src/math.ts"));
    let syms = out["outline"]["files"][0]["symbols"].as_array().unwrap();
    assert!(syms.iter().any(|s| s["name"] == "add"));
    assert!(syms.iter().any(|s| s["name"] == "multiply"));
}

#[test]
fn mcp_memory_syncs_new_external_chunk_on_chunks_dir_mtime_change() {
    let repo = setup_sample_repo();
    let mut server = McpServer::new(repo.path()).unwrap();

    let first = run_session(
        &mut server,
        &[call_req(1, "mem_search", json!({ "query": "external chunk", "limit": 5 }))],
    );
    assert_eq!(parse_tool_json(&first[0])["count"], json!(0));

    let chunks_dir = repo.path().join(".harness/memory/chunks");
    fs::create_dir_all(&chunks_dir).unwrap();
    let chunk = json!({
        "id": "01J00000000000000000000002",
        "topic_key": "gotcha/external-chunk",
        "kind": "gotcha",
        "title": "External chunk arrival",
        "what": "Teammate pulled a new memory chunk",
        "why": "MCP server must detect chunks dir mtime change",
        "location": "src/math.ts",
        "learned": "Check chunks dir mtime before skipping sync",
        "related_files": ["src/math.ts"],
        "related_symbols": [],
        "author": "teammate",
        "created_at": 1700000000000i64,
        "updated_at": 1700000000000i64,
        "expires_at": null
    });
    fs::write(chunks_dir.join("teammate-01J00000000000000000000002.jsonl"), format!("{chunk}\n"))
        .unwrap();

    let second = run_session(
        &mut server,
        &[call_req(2, "mem_search", json!({ "query": "external chunk", "limit": 5 }))],
    );
    assert_eq!(parse_tool_json(&second[0])["count"], json!(1));
}

fn chunk_line(id: &str, title: &str) -> String {
    let chunk = json!({
        "id": id,
        "topic_key": format!("gotcha/{id}"),
        "kind": "gotcha",
        "title": title,
        "what": title,
        "why": "appended to an existing chunk file",
        "location": "src/math.ts",
        "learned": title,
        "related_files": ["src/math.ts"],
        "related_symbols": [],
        "author": "teammate",
        "created_at": 1700000000000i64,
        "updated_at": 1700000000000i64,
        "expires_at": null
    });
    format!(
        "{chunk}
"
    )
}

#[test]
fn mcp_memory_syncs_a_memory_appended_to_an_existing_chunk_file() {
    let repo = setup_sample_repo();
    let mut server = McpServer::new(repo.path()).unwrap();
    let chunks_dir = repo.path().join(".harness/memory/chunks");
    fs::create_dir_all(&chunks_dir).unwrap();
    let file = chunks_dir.join("teammate-01J00000000000000000000003.jsonl");
    fs::write(&file, chunk_line("01J00000000000000000000003", "Quartz first entry")).unwrap();
    let first = run_session(
        &mut server,
        &[call_req(1, "mem_search", json!({ "query": "Zircon", "limit": 5 }))],
    );
    assert_eq!(parse_tool_json(&first[0])["count"], json!(0));

    let dir_mtime = fs::metadata(&chunks_dir).unwrap().modified().unwrap();
    let mut text = fs::read_to_string(&file).unwrap();
    text.push_str(&chunk_line("01J00000000000000000000004", "Zircon second entry"));
    fs::write(&file, text).unwrap();
    assert_eq!(fs::metadata(&chunks_dir).unwrap().modified().unwrap(), dir_mtime);

    let second = run_session(
        &mut server,
        &[call_req(2, "mem_search", json!({ "query": "Zircon", "limit": 5 }))],
    );
    assert_eq!(parse_tool_json(&second[0])["count"], json!(1));
}

#[test]
fn mcp_negotiates_protocol_version_and_emits_compact_tool_json() {
    let repo = setup_sample_repo();
    let mut server = McpServer::new(repo.path()).unwrap();
    let resps = run_session(
        &mut server,
        &[
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": { "protocolVersion": "2025-03-26" }
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "initialize"
            }),
            call_req(3, "graph_query", json!({ "term": "add", "limit": 3 })),
        ],
    );
    assert_eq!(resps[0].result.as_ref().unwrap()["protocolVersion"], json!("2025-03-26"));
    assert_eq!(resps[1].result.as_ref().unwrap()["protocolVersion"], json!("2025-11-25"));
    let text = resps[2].result.as_ref().unwrap()["content"][0]["text"].as_str().unwrap();
    assert!(!text.contains('\n'), "expected compact JSON without newlines, got: {text}");
}

#[test]
fn mcp_mem_save_before_read_still_syncs_preexisting_external_chunk() {
    let repo = setup_sample_repo();
    let chunks_dir = repo.path().join(".harness/memory/chunks");
    fs::create_dir_all(&chunks_dir).unwrap();
    let chunk = json!({
        "id": "01J00000000000000000000009",
        "topic_key": "decision/preexisting-team-chunk",
        "kind": "decision",
        "title": "Preexisting teammate insight",
        "what": "Already on disk before MCP server first saves",
        "why": "mem_save must never mask initial chunk sync",
        "location": "src/math.ts",
        "learned": "Keep chunks_synced_once false until sync runs",
        "related_files": ["src/math.ts"],
        "related_symbols": [],
        "author": "teammate",
        "created_at": 1700000000000i64,
        "updated_at": 1700000000000i64,
        "expires_at": null
    });
    fs::write(chunks_dir.join("teammate-01J00000000000000000000009.jsonl"), format!("{chunk}\n"))
        .unwrap();

    let mut server = McpServer::new(repo.path()).unwrap();
    let resps = run_session(
        &mut server,
        &[
            call_req(
                1,
                "mem_save",
                json!({
                    "kind": "decision",
                    "title": "Local save first",
                    "what": "Save before any read tool",
                    "why": "Repro sync-masking P0",
                    "where": "src/app.ts",
                    "learned": "Must not skip teammate chunk sync"
                }),
            ),
            call_req(2, "mem_search", json!({ "query": "Preexisting teammate", "limit": 5 })),
        ],
    );
    assert_eq!(parse_tool_json(&resps[0])["saved"], json!(true));
    assert_eq!(
        parse_tool_json(&resps[1])["hits"][0]["topic_key"],
        json!("decision/preexisting-team-chunk"),
        "the teammate chunk on disk must be synced and rank first"
    );
}

/// The memory record `mem_get` returns for `key`.
fn work_record(server: &mut McpServer, key: &str) -> Value {
    let got = run_session(server, &[call_req(6, "mem_get", json!({ "id": key }))]);
    parse_tool_json(&got[0])["observation"].clone()
}

#[test]
fn mcp_task_lifecycle_start_update_resume_and_done() {
    let repo = setup_sample_repo();
    let mut server = McpServer::new(repo.path()).unwrap();
    let resps = run_session(
        &mut server,
        &[
            call_req(
                1,
                "task_start",
                json!({
                    "task_id": "F010", "group": "core",
                    "title": "Reorganización visual del módulo de cobros",
                    "summary": "Analizados componentes existentes"
                }),
            ),
            call_req(
                2,
                "task_update",
                json!({
                    "task_id": "core/F010",
                    "summary": "Actualizadas tarjetas principales",
                    "done_steps": ["Refactorizadas tarjetas"],
                    "next_steps": ["Actualizar filtros", "Correr tests"],
                    "files": ["src/app.ts"]
                }),
            ),
            call_req(3, "task_resume", json!({})),
            call_req(
                4,
                "task_done",
                json!({
                    "task_id": "core/F010",
                    "summary": "Módulo y filtros verificados",
                    "evidence": "Tests verdes"
                }),
            ),
            call_req(5, "task_list", json!({ "group": "core", "limit": 5 })),
        ],
    );

    let started = parse_tool_json(&resps[0]);
    assert_eq!(started["task_id"], json!("core/F010"));
    assert_eq!(started["progress_file"], json!(".harness/tasks/core/F010/progress.md"));
    assert_eq!(
        parse_tool_json(&resps[1])["next_steps"],
        json!(["Actualizar filtros", "Correr tests"])
    );

    let resumed = parse_tool_json(&resps[2]);
    assert_eq!(resumed["found"], json!(true));
    assert_eq!(resumed["brief"]["done_steps"], json!(["Refactorizadas tarjetas"]));
    assert!(resumed["progress_markdown"].as_str().unwrap().contains("Actualizar filtros"));

    assert_eq!(parse_tool_json(&resps[3])["status"], json!("done"));
    assert_eq!(parse_tool_json(&resps[4])["tasks"][0]["status"], json!("done"));

    let memory = &parse_tool_json(&resps[3])["memory"];
    assert!(memory["hint"].as_str().unwrap().contains("mem_save"), "{memory}");
    assert_work_record(&mut server, memory["recorded"].as_str().unwrap_or_default());
}

/// Local tasks name the author in their memory key; the record holds the summary and evidence.
fn assert_work_record(server: &mut McpServer, key: &str) {
    assert!(key.starts_with("session:task:core/F010@"), "{key}");
    let record = &work_record(server, key);
    assert_eq!(record["kind"], json!("session"), "{record}");
    assert_eq!(record["what"], json!("Módulo y filtros verificados"), "{record}");
    assert!(record["learned"].as_str().unwrap().contains("Tests verdes"), "{record}");
    assert_eq!(record["related_files"], json!(["src/app.ts"]), "{record}");
}

#[test]
fn mcp_task_record_validation_and_skip() {
    let repo = setup_sample_repo();
    let mut server = McpServer::new(repo.path()).unwrap();
    let resps = run_session(
        &mut server,
        &[
            call_req(1, "task_record", json!({ "title": "   ", "summary": "Empty title fails" })),
            call_req(
                2,
                "task_record",
                json!({ "title": "Fix header?", "summary": "Allowed title" }),
            ),
            call_req(3, "task_skip", json!({ "reason": "Ajuste menor de padding" })),
        ],
    );
    assert_eq!(resps[0].result.as_ref().unwrap()["isError"], json!(true));
    assert_eq!(parse_tool_json(&resps[1])["title"], json!("Fix header?"));
    assert_eq!(parse_tool_json(&resps[2])["skipped"], json!(true));
    assert_eq!(anvil_tasks::list_tasks(repo.path()).unwrap().len(), 1);
}

#[test]
fn mcp_context_pack_returns_bounded_graph_and_memory_packet() {
    let repo = setup_sample_repo();
    let mut server = McpServer::new(repo.path()).unwrap();
    let resps = run_session(
        &mut server,
        &[
            call_req(
                1,
                "mem_save",
                json!({
                    "kind": "decision",
                    "title": "Keep add pure",
                    "what": "Pure math add helper in src/math.ts",
                    "why": "Deterministic arithmetic",
                    "where": "src/math.ts",
                    "learned": "Avoid IO inside add",
                    "related_files": ["src/math.ts"],
                    "related_symbols": ["add"]
                }),
            ),
            call_req(2, "context_pack", json!({ "targets": ["add"], "max_tokens": 1200 })),
            call_req(3, "context_pack", json!({ "targets": [] })),
        ],
    );

    let obs_id = parse_tool_json(&resps[0])["observation"]["id"].as_str().unwrap().to_owned();
    let pack = parse_tool_json(&resps[1]);
    assert_eq!(pack["targets"], json!(["add"]));
    assert!(pack["resolved_files"].as_array().unwrap().iter().any(|f| f == "src/math.ts"));
    let outlines = pack["outlines"].as_array().unwrap();
    assert!(outlines.iter().any(|o| {
        o["file"] == "src/math.ts"
            && o["symbols"].as_array().unwrap().iter().any(|s| s["name"] == "add")
    }));
    assert!(!pack["edges"].as_array().unwrap().is_empty());
    assert!(pack["memories"].as_array().unwrap().iter().any(|m| m["id"] == obs_id));
    assert!(pack["related_tests"].is_array());
    let est = pack["estimated_tokens"].as_u64().unwrap();
    assert!(est > 0 && est <= 1200);
    assert_eq!(resps[2].result.as_ref().unwrap()["isError"], json!(true));
}

#[test]
fn mcp_code_exec_multistep_roundtrip() {
    let repo = setup_sample_repo();
    let mut server = McpServer::new(repo.path()).unwrap();
    let resps = run_session(
        &mut server,
        &[
            call_req(
                1,
                "code_exec",
                json!({
                    "script": "const hits = anvil.graph_query({ term: 'add', limit: 5 }).hits; const out = []; for (const h of hits) { const exp = anvil.graph_explain({ target: h.id }); if (exp.found && exp.explain && exp.explain.node) out.push(exp.explain.node.label); } return out;"
                }),
            ),
            call_req(
                2,
                "code_exec",
                json!({ "script": "return anvil.call('task_record', { title: 'x', summary: 'y' });" }),
            ),
        ],
    );
    let ok_val = parse_tool_json(&resps[0]);
    assert!(ok_val["calls_executed"].as_u64().unwrap() >= 2);
    assert!(ok_val["result"].as_array().unwrap().iter().any(|v| v == "add"));
    assert_eq!(resps[1].result.as_ref().unwrap()["isError"], json!(true));
}

#[test]
fn mcp_review_log_records_a_finding_and_reports_the_category() {
    let repo = setup_sample_repo();
    let mut server = McpServer::new(repo.path()).unwrap();
    let args = json!({
        "description": "unchecked input reaches the parser",
        "category": "error-handling",
        "severity": "high",
        "file": "src/a.ts:3"
    });
    let resps = run_session(
        &mut server,
        &[
            call_req(1, "review_log", args),
            call_req(2, "review_log", json!({ "description": "x", "category": "Bad Slug" })),
        ],
    );
    let ok = resps[0].result.as_ref().unwrap();
    assert_eq!(ok["isError"], false);
    let payload: Value = serde_json::from_str(ok["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(payload["recorded"], true);
    assert_eq!(payload["new_category"], true);
    assert_eq!(payload["after_green"], false);
    assert_eq!(payload["finding"]["category"], "error-handling");
    assert_eq!(resps[1].result.as_ref().unwrap()["isError"], true);
}

/// A file edited behind the hooks' back (a shell command, `git checkout`, a formatter) is
/// re-indexed before the graph answers: the symbol is read from its new lines, not the old ones.
#[test]
fn mcp_read_symbol_follows_a_file_edited_outside_the_hooks() {
    let repo = setup_sample_repo();
    let mut server = McpServer::new(repo.path()).unwrap();
    let before =
        run_session(&mut server, &[call_req(1, "graph_read_symbol", json!({ "symbol": "add" }))]);
    assert_eq!(parse_tool_json(&before[0])["slice"]["start_line"], json!(1));

    let shifted = "// one\n// two\n// three\nexport function add(a: number, b: number): number {\n  return a + b;\n}\n";
    fs::write(repo.path().join("src/math.ts"), shifted).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let after =
        run_session(&mut server, &[call_req(2, "graph_read_symbol", json!({ "symbol": "add" }))]);
    let slice = &parse_tool_json(&after[0])["slice"];
    assert_eq!(slice["start_line"], json!(4), "{slice}");
    assert!(slice["body"].as_str().unwrap().starts_with("export function add"), "{slice}");
}

/// One task at a time: a second `task_start` is refused while the first is in progress, and
/// closing through `task_update` records the work like `task_done`.
#[test]
fn mcp_task_start_refuses_a_second_open_task_and_task_update_done_records_the_work() {
    let repo = setup_sample_repo();
    let mut server = McpServer::new(repo.path()).unwrap();
    let resps = run_session(
        &mut server,
        &[
            call_req(1, "task_start", json!({ "title": "First task" })),
            call_req(2, "task_start", json!({ "title": "Second task" })),
            call_req(
                3,
                "task_update",
                json!({ "task_id": "T-001", "summary": "finished", "status": "done" }),
            ),
            call_req(4, "task_start", json!({ "title": "Second task" })),
        ],
    );
    assert_eq!(parse_tool_json(&resps[0])["task_id"], json!("T-001"));
    let refused = resps[1].result.as_ref().expect("result");
    assert_eq!(refused["isError"], json!(true), "{refused}");
    assert!(refused["content"][0]["text"].as_str().unwrap().contains("T-001 is still in progress"));
    let closed = parse_tool_json(&resps[2]);
    assert_eq!(closed["status"], json!("done"));
    let recorded = closed["memory"]["recorded"].as_str().unwrap_or_default();
    assert!(recorded.starts_with("session:task:T-001@"), "{closed}");
    assert_eq!(parse_tool_json(&resps[3])["task_id"], json!("T-002"));
}

/// `context_pack` brings the memories linked to a symbol target, and `mem_save` refuses a scope it
/// does not know instead of saving to the repository.
#[test]
fn mcp_context_pack_finds_symbol_memories_and_mem_save_rejects_unknown_scopes() {
    let repo = setup_sample_repo();
    let mut server = McpServer::new(repo.path()).unwrap();
    let memory = json!({
        "kind": "gotcha",
        "title": "runApp adds before it logs",
        "what": "The sum is computed first.",
        "why": "Order matters for the log.",
        "where": "src/app.ts",
        "learned": "Keep the order.",
        "related_symbols": ["runApp"],
    });
    let mut unknown = memory.clone();
    unknown["scope"] = json!("user");
    let resps = run_session(
        &mut server,
        &[
            call_req(1, "mem_save", memory),
            call_req(2, "context_pack", json!({ "targets": ["runApp"] })),
            call_req(3, "mem_save", unknown),
        ],
    );
    parse_tool_json(&resps[0]);
    let pack = parse_tool_json(&resps[1]);
    let titles: Vec<&str> =
        pack["memories"].as_array().unwrap().iter().filter_map(|m| m["title"].as_str()).collect();
    assert!(titles.contains(&"runApp adds before it logs"), "{pack}");
    let refused = resps[2].result.as_ref().expect("result");
    assert_eq!(refused["isError"], json!(true), "{refused}");
    assert!(refused["content"][0]["text"].as_str().unwrap().contains("invalid `scope`"));
}

/// `graph_read_symbol` takes a member the way `search` prints it.
#[test]
fn mcp_read_symbol_accepts_the_qualified_names_search_prints() {
    let repo = setup_sample_repo();
    fs::write(
        repo.path().join("src/cart.ts"),
        "export class Cart {\n  total(): number {\n    return 0;\n  }\n}\n",
    )
    .unwrap();
    let mut server = McpServer::new(repo.path()).unwrap();
    let resps = run_session(
        &mut server,
        &[
            call_req(1, "graph_read_symbol", json!({ "symbol": "Cart.total" })),
            call_req(2, "graph_read_symbol", json!({ "symbol": "Cart::total" })),
        ],
    );
    for resp in &resps {
        let out = parse_tool_json(resp);
        assert_eq!(out["found"], json!(true), "{out}");
        assert!(out["slice"]["body"].as_str().unwrap().contains("total(): number"), "{out}");
    }
}

/// A task an agent creates can carry the command that verifies it, and an update can change it.
#[test]
fn mcp_tasks_carry_a_verify_command() {
    let repo = setup_sample_repo();
    let mut server = McpServer::new(repo.path()).unwrap();
    let resps = run_session(
        &mut server,
        &[
            call_req(1, "task_start", json!({ "title": "Checked task", "verify": "echo first" })),
            call_req(2, "task_get", json!({ "task_id": "T-001" })),
            call_req(
                3,
                "task_update",
                json!({ "task_id": "T-001", "summary": "stricter check", "verify": "echo second" }),
            ),
            call_req(4, "task_get", json!({ "task_id": "T-001" })),
        ],
    );
    let first = parse_tool_json(&resps[1]);
    assert!(first.to_string().contains("echo first"), "{first}");
    let second = parse_tool_json(&resps[3]);
    assert!(second.to_string().contains("echo second"), "{second}");
}

fn modern(id: i64, method: &str, mut params: Value) -> Value {
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": {},
        "io.modelcontextprotocol/clientInfo": { "name": "test", "version": "1" }
    });
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
}

#[test]
fn mcp_answers_the_stateless_2026_07_28_protocol_without_initialize() {
    let repo = setup_sample_repo();
    let mut server = McpServer::new(repo.path()).unwrap();
    let mut wrong_version = modern(4, "tools/list", json!({}));
    wrong_version["params"]["_meta"]["io.modelcontextprotocol/protocolVersion"] =
        json!("2099-01-01");
    let mut no_caps = modern(5, "tools/list", json!({}));
    no_caps["params"]["_meta"]
        .as_object_mut()
        .unwrap()
        .remove("io.modelcontextprotocol/clientCapabilities");
    let resps = run_session(
        &mut server,
        &[
            modern(1, "server/discover", json!({})),
            modern(2, "tools/list", json!({})),
            modern(
                3,
                "tools/call",
                json!({ "name": "graph_query", "arguments": { "term": "add" } }),
            ),
            wrong_version,
            no_caps,
            json!({ "jsonrpc": "2.0", "id": 6, "method": "tools/list" }),
        ],
    );
    assert_discover(resps[0].result.as_ref().unwrap());
    assert_modern_list(resps[1].result.as_ref().unwrap());

    let call = resps[2].result.as_ref().unwrap();
    assert_eq!(call["resultType"], "complete");
    assert_eq!(call["isError"], false);

    let unsupported = resps[3].error.as_ref().unwrap();
    assert_eq!(unsupported.code, -32022);
    assert_eq!(unsupported.data.as_ref().unwrap()["requested"], "2099-01-01");
    assert_eq!(resps[4].error.as_ref().unwrap().code, -32602, "clientCapabilities is required");

    let legacy = resps[5].result.as_ref().unwrap();
    assert!(legacy.get("resultType").is_none() && legacy.get("ttlMs").is_none(), "legacy shape");
}

fn assert_discover(discover: &Value) {
    assert_eq!(discover["resultType"], "complete");
    assert_eq!(discover["supportedVersions"][0], "2026-07-28");
    assert!(discover["capabilities"]["extensions"]["io.modelcontextprotocol/tasks"].is_object());
    assert!(discover["capabilities"]["extensions"]["io.modelcontextprotocol/skills"].is_object());
    assert!(discover["capabilities"]["resources"].is_object(), "skills are read as resources");
    assert!(discover["instructions"].as_str().unwrap().contains("graph"));
    assert_eq!(discover["_meta"]["io.modelcontextprotocol/serverInfo"]["name"], "anvil-mcp");
    assert!(discover["ttlMs"].as_u64().unwrap() > 0);
}

fn assert_modern_list(list: &Value) {
    assert_eq!(list["resultType"], "complete");
    assert_eq!(list["cacheScope"], "public");
    assert!(list["ttlMs"].as_u64().unwrap() > 0);
    assert!(list["tools"].as_array().unwrap().iter().any(|t| t["name"] == "check"));
}

#[test]
fn mcp_tasks_ask_for_a_verify_command_and_say_when_it_never_ran() {
    let repo = setup_sample_repo();
    let mut server = McpServer::new(repo.path()).unwrap();
    let resps = run_session(
        &mut server,
        &[
            call_req(1, "task_start", json!({ "title": "Round the invoice totals" })),
            call_req(2, "task_done", json!({ "task_id": "T-001", "summary": "Rounded" })),
            call_req(
                3,
                "task_start",
                json!({ "task_id": "T-001", "verify": "cargo test -p billing" }),
            ),
            call_req(
                4,
                "task_done",
                json!({ "task_id": "T-001", "summary": "Rounded", "evidence": "looked at it" }),
            ),
        ],
    );
    let hint = |at: usize| parse_tool_json(&resps[at])["verify_hint"].to_string();
    assert!(hint(0).contains("has no verify command"), "{}", hint(0));
    assert!(hint(1).contains("neither a verify command nor evidence"), "{}", hint(1));
    assert_eq!(hint(2), "null", "the command given to an existing task is kept");
    assert!(hint(3).contains("cargo test -p billing"), "{}", hint(3));

    let ran = anvil_tasks::verification::run_evidence(0, "PASS");
    anvil_tasks::record_task_progress(
        repo.path(),
        "T-001",
        "ana",
        anvil_tasks::ProgressUpdate {
            status: anvil_tasks::TaskStatus::Done,
            summary: "Rounded",
            evidence: Some(&ran),
            ..Default::default()
        },
    )
    .unwrap();
    let task = anvil_tasks::read_single_task(repo.path(), "T-001").unwrap();
    assert_eq!(anvil_tasks::verification::close_hint(repo.path(), &task), None);
}
