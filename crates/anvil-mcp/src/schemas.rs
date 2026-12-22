//! JSON Schema definitions for all 29 unified `search`, `graph_*`, `context_pack`, `grep`, `code_exec`, `check`, `mem_*`, `task_*`, `review_*`, and `issue_report` MCP tools.

use serde_json::{Value, json};

/// Returns JSON Schema definitions for all 29 unified `search`, `graph_*`, `context_pack`, `grep`, `code_exec`, `check`, `mem_*`, `task_*`, `review_*`, and `issue_report` tools.
pub fn tool_definitions() -> Vec<Value> {
    let mut tools = graph_core_schemas();
    tools.extend(graph_inspect_schemas());
    tools.push(search_schema());
    tools.push(grep_schema());
    tools.push(code_exec_schema());
    tools.push(check_schema());
    tools.extend(memory_tool_schemas());
    tools.extend(task_tool_schemas());
    tools.push(review_log_schema());
    tools.extend(review_gate_schemas());
    tools.push(issue_report_schema());
    for tool in &mut tools {
        if tool["name"].as_str().is_some_and(|name| ALWAYS_LOADED.contains(&name)) {
            tool["_meta"] = json!({ ALWAYS_LOAD_KEY: true });
        }
    }
    tools
}

/// The lookup tools the graph -> docs -> code order starts with: Claude Code loads these upfront
/// instead of deferring them behind its tool search, so they cost no more to reach than `Grep`.
const ALWAYS_LOADED: &[&str] = &["search", "graph_read_symbol", "graph_outline"];
/// Claude Code's per-tool `_meta` key for tools to load upfront.
const ALWAYS_LOAD_KEY: &str = "anthropic/alwaysLoad";

fn check_schema() -> Value {
    tool_schema(
        "check",
        "Run Anvil's tiered verification of the current changes (`anvil check`): Tier 0 AST rules, Tier 1 impact + typecheck + targeted tests, Tier 2 dependencies and visual QA. Returns PASS or the failures (long output shortened, full log path given). Clients that support MCP tasks get it as a background task to poll, so you can keep working while it runs.",
        json!({
            "type": "object",
            "properties": {
                "tier": { "type": "integer", "minimum": 0, "maximum": 2, "description": "Force a tier; by default the diff decides." },
                "scope": { "type": "string", "description": "Check only changes inside these files or directories (an executor's `SCOPE:`)." },
                "no_tests": { "type": "boolean", "description": "Skip Tier 1 targeted tests." },
                "staged": { "type": "boolean", "description": "Verify only staged files." }
            }
        }),
    )
}

fn issue_report_schema() -> Value {
    tool_schema(
        "issue_report",
        "Report a defect of Anvil itself, not of the project: a check or rule that flags valid code, a guard or gate that blocks a legitimate step, a crash or internal error, a misleading message. Report it instead of silently working around it; one report per defect. It is sanitized (paths, project names, e-mails, secrets removed) and queued; the user files it on Anvil's public repository with `anvil issue send`, or turns on filing at the end of the turn. Give the exact message as evidence and minimal steps a maintainer can reproduce without the project.",
        json!({
            "type": "object",
            "properties": {
                "kind": { "type": "string", "enum": ["false_positive", "wrong_block", "bug", "crash", "docs"], "default": "bug" },
                "component": { "type": "string", "description": "The part of Anvil at fault: a rule id (root-hygiene), a command (anvil check), a hook (PreToolUse token guard)." },
                "title": { "type": "string", "description": "One line, about Anvil's behaviour, without project names." },
                "what_happened": { "type": "string" },
                "expected": { "type": "string" },
                "steps": { "type": "array", "items": { "type": "string" }, "description": "Minimal reproduction from an empty folder." },
                "evidence": { "type": "string", "description": "The exact message or output." }
            },
            "required": ["component", "title", "what_happened"]
        }),
    )
}

fn search_schema() -> Value {
    tool_schema(
        "search",
        "Start here: looks the query up in the code graph, then the living docs, then the code (grep) only if needed.",
        json!({
            "type": "object",
            "properties": {
                "query": { "type": "string", "description": "Symbol, file, concept, or text to find; quote it (\"...\") to search the code for that exact text." },
                "code": { "type": "boolean", "default": false, "description": "Also search the code (grep) even when the graph and docs answered." },
                "limit": { "type": "integer", "minimum": 1, "maximum": 50, "default": 8, "description": "Most graph hits listed (docs list at most 5)." },
                "max_tokens": { "type": "integer", "minimum": 100, "maximum": 16000, "default": 1200, "description": "Token budget shared by the graph, docs, and code sections." }
            },
            "required": ["query"]
        }),
    )
}

fn grep_schema() -> Value {
    tool_schema(
        "grep",
        "Fast code search (ripgrep engine, gitignore-aware) with results grouped by file and annotated with the enclosing symbol; use after graph_query/graph_outline for exact text.",
        json!({
            "type": "object",
            "properties": {
                "pattern": { "type": "string", "description": "Regex to search for (literal when `fixed_strings`); lowercase patterns match case-insensitively." },
                "paths": { "type": "array", "items": { "type": "string" }, "description": "Repo-relative files or directories to search (default: whole repository)." },
                "glob": { "description": "Ripgrep-style glob or list of globs, e.g. `*.rs` or `!tests/**`.", "oneOf": [{ "type": "string" }, { "type": "array", "items": { "type": "string" } }] },
                "ignore_case": { "type": "boolean", "default": false },
                "fixed_strings": { "type": "boolean", "default": false },
                "word": { "type": "boolean", "default": false, "description": "Match whole words only." },
                "context": { "type": "integer", "minimum": 0, "maximum": 10, "default": 0, "description": "Context lines around each match." },
                "max_matches": { "type": "integer", "minimum": 1, "maximum": 500, "default": 50 },
                "max_tokens": { "type": "integer", "minimum": 100, "maximum": 16000, "default": 1500 }
            },
            "required": ["pattern"]
        }),
    )
}

fn review_log_schema() -> Value {
    tool_schema(
        "review_log",
        "Record a real problem found while reviewing work that already passed `anvil check`, so the escape rate shows which categories should become rules. Never use it for style preferences.",
        json!({
            "type": "object",
            "properties": {
                "description": { "type": "string", "description": "What was wrong, in one sentence." },
                "category": { "type": "string", "description": "Kebab-case slug, e.g. `error-handling` or `dead-code`." },
                "severity": { "type": "string", "enum": ["high", "medium", "low"], "default": "medium" },
                "file": { "type": "string", "description": "`path` or `path:line`." },
                "source": { "type": "string", "enum": ["orchestrator", "human", "ci", "tool"], "default": "orchestrator" }
            },
            "required": ["description", "category"]
        }),
    )
}

fn review_gate_schemas() -> Vec<Value> {
    vec![
        tool_schema(
            "review_packet",
            "Build the compact review of a task's change (files, line and assertion counts, last check, checklist, capped diff) and remember it for `review_approve`. In orchestrator mode a task with changed files cannot close until its current packet is approved.",
            json!({
                "type": "object",
                "properties": {
                    "task_id": { "type": "string", "description": "Task to review; defaults to the active task." }
                }
            }),
        ),
        tool_schema(
            "review_approve",
            "Approve a task's change after reading its `review_packet` and finding no remaining problems. Refused when the task's files changed after the packet.",
            json!({
                "type": "object",
                "properties": {
                    "task_id": { "type": "string" },
                    "summary": { "type": "string", "description": "What you verified, in one sentence." }
                },
                "required": ["task_id", "summary"]
            }),
        ),
    ]
}

fn code_exec_schema() -> Value {
    tool_schema(
        "code_exec",
        "Execute a sandboxed JS snippet (`anvil.<tool>(args)`) to batch/filter multiple read-only graph, memory, and task queries in one turn without flooding context.",
        json!({
            "type": "object",
            "properties": {
                "script": { "type": "string", "description": "JS function body using `anvil.graph_query(...)`, `anvil.mem_search(...)`, etc. and returning a filtered JSON result." },
                "max_calls": { "type": "integer", "minimum": 1, "maximum": 64, "default": 32 }
            },
            "required": ["script"]
        }),
    )
}

fn graph_core_schemas() -> Vec<Value> {
    vec![
        tool_schema(
            "graph_impact",
            "Compute reverse-BFS blast radius and affected tests from changed files.",
            json!({
                "type": "object",
                "properties": {
                    "files": { "type": "array", "items": { "type": "string" }, "description": "Repo-relative changed files (defaults to git working tree diff)." },
                    "depth": { "type": "integer", "minimum": 1, "default": 2 },
                    "typecheck": { "type": "boolean", "default": false }
                }
            }),
        ),
        tool_schema(
            "graph_origin",
            "Trace upstream definition/source-of-truth for anti-slop edits.",
            json!({
                "type": "object",
                "properties": {
                    "target": { "type": "string", "description": "Symbol name, file path, or graph node ID." }
                },
                "required": ["target"]
            }),
        ),
        tool_schema(
            "graph_query",
            "BM25/token-scored search across code graph symbols, files, and semantic nodes.",
            json!({
                "type": "object",
                "properties": {
                    "term": { "type": "string" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 100, "default": 10 }
                },
                "required": ["term"]
            }),
        ),
        tool_schema(
            "graph_path",
            "Find shortest directed dependency path between two symbols or files.",
            json!({
                "type": "object",
                "properties": {
                    "from": { "type": "string" },
                    "to": { "type": "string" }
                },
                "required": ["from", "to"]
            }),
        ),
    ]
}

fn graph_inspect_schemas() -> Vec<Value> {
    vec![
        tool_schema(
            "graph_explain",
            "Inspect incoming/outgoing neighbors, community, and god-node status for a node.",
            json!({
                "type": "object",
                "properties": {
                    "target": { "type": "string" }
                },
                "required": ["target"]
            }),
        ),
        tool_schema(
            "graph_read_symbol",
            "Read only the AST line span of a symbol (plus optional imports) without loading the whole file.",
            json!({
                "type": "object",
                "properties": {
                    "symbol": { "type": "string", "description": "Symbol name, `file::symbol`, or graph node ID." },
                    "include_imports": { "type": "boolean", "default": true }
                },
                "required": ["symbol"]
            }),
        ),
        tool_schema(
            "graph_outline",
            "Return a compact signature-only outline for a file, directory, or repository within a token budget.",
            json!({
                "type": "object",
                "properties": {
                    "target": { "type": "string", "description": "Optional repo-relative file or directory prefix (omit for entire repo)." },
                    "max_tokens": { "type": "integer", "minimum": 1, "maximum": 16000, "default": 1500 }
                }
            }),
        ),
        tool_schema(
            "context_pack",
            "Build a minimal token-budgeted context packet (target outlines, 1-hop dependencies, linked memories, and related tests) for subagent delegation.",
            json!({
                "type": "object",
                "properties": {
                    "targets": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Repo-relative file paths or symbol names."
                    },
                    "max_tokens": { "type": "integer", "minimum": 200, "maximum": 8000, "default": 1200 }
                },
                "required": ["targets"]
            }),
        ),
    ]
}

fn memory_tool_schemas() -> Vec<Value> {
    vec![
        mem_save_schema(),
        tool_schema(
            "mem_search",
            "BM25 FTS5 progressive-disclosure memory search over the repository's and the user's global memory (hits marked `scope: global`), returning compact hits.",
            json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string" },
                    "kind": { "type": "string", "enum": ["decision", "gotcha", "domain", "session"] },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 100, "default": 10 }
                },
                "required": ["query"]
            }),
        ),
        tool_schema(
            "mem_timeline",
            "Return chronological neighborhood around a memory ID or topic_key.",
            json!({
                "type": "object",
                "properties": {
                    "id_or_topic": { "type": "string" },
                    "before": { "type": "integer", "minimum": 0, "default": 5 },
                    "after": { "type": "integer", "minimum": 0, "default": 5 }
                },
                "required": ["id_or_topic"]
            }),
        ),
        tool_schema(
            "mem_get",
            "Load full observation body by ID (or topic_key fallback).",
            json!({
                "type": "object",
                "properties": { "id": { "type": "string" } },
                "required": ["id"]
            }),
        ),
        tool_schema(
            "mem_context",
            "Load token-budgeted session startup memory context.",
            json!({
                "type": "object",
                "properties": {
                    "max_tokens": { "type": "integer", "minimum": 1, "maximum": 8000, "default": 800 }
                }
            }),
        ),
    ]
}

fn mem_save_schema() -> Value {
    tool_schema(
        "mem_save",
        "Persist or upsert a memory observation (decision, gotcha, domain, or session) with secret redaction. `scope: global` keeps facts about the machine or the person (installed tools and where, preferences) in the user's global memory, seen from every repository; the default `repo` scope is shared with the team through Git.",
        json!({
            "type": "object",
            "properties": {
                "kind": { "type": "string", "enum": ["decision", "gotcha", "domain", "session"] },
                "title": { "type": "string" },
                "what": { "type": "string" },
                "why": { "type": "string" },
                "where": { "type": "string" },
                "learned": { "type": "string" },
                "topic_key": { "type": "string" },
                "related_files": { "type": "array", "items": { "type": "string" } },
                "related_symbols": { "type": "array", "items": { "type": "string" } },
                "ttl_seconds": { "type": "integer" },
                "quotes": {
                    "type": "array",
                    "description": "Exact lines of source the memory rests on ({file, text}); the memory is reported stale once a quoted text is no longer in its file. Quote what you saw, not a paraphrase.",
                    "items": {
                        "type": "object",
                        "properties": { "file": { "type": "string" }, "text": { "type": "string" } },
                        "required": ["file", "text"]
                    }
                },
                "scope": { "type": "string", "enum": ["repo", "global"], "default": "repo" }
            },
            "required": ["kind", "title", "what", "why", "where", "learned"]
        }),
    )
}

fn task_tool_schemas() -> Vec<Value> {
    vec![
        task_start_schema(),
        task_update_schema(),
        task_record_schema(),
        task_done_schema(),
        tool_schema(
            "task_resume",
            "Load the compact crash-recovery brief (`progress.md`, `done_steps`, `next_steps`, `touched_files`, last command result, dirty files) for an interrupted `in_progress` task or explicit `task_id`.",
            json!({
                "type": "object",
                "properties": {
                    "task_id": { "type": "string", "description": "Optional task ID (`voz/F001` or `T-001`); defaults to active/latest `in_progress` task." }
                }
            }),
        ),
        tool_schema(
            "task_skip",
            "Explicitly skip task creation for minor tweaks or non-task work so noise never enters tasks.json.",
            json!({
                "type": "object",
                "properties": {
                    "reason": { "type": "string", "description": "Brief reason why these edits do not warrant a standalone task." }
                },
                "required": ["reason"]
            }),
        ),
        tool_schema(
            "task_list",
            "List tasks in `.harness/tasks/` (optionally filtered by group or status) with compact summaries without loading full feature specs.",
            json!({
                "type": "object",
                "properties": {
                    "group": { "type": "string", "description": "Optional group subdirectory/project filter (e.g. `voz`, `avatar`)." },
                    "status": { "type": "string", "enum": ["not_started", "in_progress", "blocked", "done"] },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 100, "default": 15 }
                }
            }),
        ),
        tool_schema(
            "task_get",
            "Read full details for a single task/feature ID (`voz/F001` or `T-001`) including `behavior`, `verify`, `evidence`, status, and entries.",
            json!({
                "type": "object",
                "properties": {
                    "task_id": { "type": "string" }
                },
                "required": ["task_id"]
            }),
        ),
    ]
}

fn task_done_schema() -> Value {
    tool_schema(
        "task_done",
        "Complete an existing task ID (updates `progress.md`, `entries/`, and `tasks.json`) or append final verified edits belonging to that deliverable. Refused while its `verify` command has no pass for the current files, unless `evidence` says what else checked them.",
        json!({
            "type": "object",
            "properties": {
                "task_id": { "type": "string" },
                "summary": { "type": "string" },
                "evidence": { "type": "string", "description": "What checked the current code, when it was not the task's `verify` command." },
                "files": { "type": "array", "items": { "type": "string" } }
            },
            "required": ["task_id", "summary"]
        }),
    )
}

fn task_start_schema() -> Value {
    tool_schema(
        "task_start",
        "Mark an existing task (`task_id`) as `in_progress` or create & start a new tracked task (`title`) before making edits. Writes `progress.md` and updates `tasks.json`.",
        json!({
            "type": "object",
            "properties": {
                "task_id": { "type": "string", "description": "Existing queued ID (`voz/F001`, `T-001`) or custom short ID for a new task." },
                "title": { "type": "string", "description": "Concise title when creating a new task." },
                "group": { "type": "string", "description": "Optional subdirectory group under `.harness/tasks/` when creating a new task." },
                "summary": { "type": "string", "description": "Optional initial scope or plan note." },
                "verify": { "type": "string", "description": "Command that checks the task (`cargo test -p x`); `anvil tasks verify <ID> --record` runs it." }
            }
        }),
    )
}

fn task_update_schema() -> Value {
    tool_schema(
        "task_update",
        "Log incremental progress, completed steps, remaining next steps, or blockers onto a task (updates `progress.md`, `entries/`, `tasks.json`, and active crash-recovery state).",
        json!({
            "type": "object",
            "properties": {
                "task_id": { "type": "string" },
                "summary": { "type": "string" },
                "status": { "type": "string", "enum": ["not_started", "in_progress", "blocked", "done"], "default": "in_progress" },
                "done_steps": { "type": "array", "items": { "type": "string" } },
                "next_steps": { "type": "array", "items": { "type": "string" } },
                "blocker": { "type": "string" },
                "evidence": { "type": "string" },
                "verify": { "type": "string", "description": "Sets or changes the command `anvil tasks verify <ID>` runs." },
                "files": { "type": "array", "items": { "type": "string" } }
            },
            "required": ["task_id", "summary"]
        }),
    )
}

fn task_record_schema() -> Value {
    tool_schema(
        "task_record",
        "Create and record a task in one step (e.g. 'Reorganización visual del módulo X'). Prefer `task_start` -> `task_update` -> `task_done` for multi-step work, or `task_skip` for trivial tweaks.",
        json!({
            "type": "object",
            "properties": {
                "group": { "type": "string", "description": "Optional subdirectory group under `.harness/tasks/` (e.g. `voz`)." },
                "task_id": { "type": "string", "description": "Optional short code like `F039` or `AUTH-01`; auto-generates `T-001`, `T-002`, ... when omitted." },
                "title": { "type": "string", "description": "Concise single-line task title." },
                "summary": { "type": "string", "description": "Concise 1-2 sentence technical summary of changes." },
                "status": { "type": "string", "enum": ["not_started", "done", "in_progress", "blocked"], "default": "done" },
                "files": { "type": "array", "items": { "type": "string" } }
            },
            "required": ["title", "summary"]
        }),
    )
}

fn tool_schema(name: &str, description: &str, input_schema: Value) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": input_schema,
    })
}
