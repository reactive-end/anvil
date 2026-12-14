//! MCP tool handlers for `anvil-memory`: save, search, timeline, get, and context.

use anvil_core::config::AnvilConfig;
use anvil_core::isolation::Isolation;
use anvil_memory::{
    MemoryKind, ObservationInput, kept_in_repo_note, merge_hits, project_bound_reason,
};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use crate::McpServer;

/// Dispatches a `mem_*` MCP tool call: saves go to the repository's memory, or with
/// `scope: "global"` to the user's global one; reads merge both (see [`anvil_memory::MemoryScope`]).
pub fn call_memory_tool(server: &mut McpServer, name: &str, args: &Value) -> Result<Value> {
    match name {
        "mem_save" => handle_save(server, args),
        "mem_search" => handle_search(server, args),
        "mem_timeline" => handle_timeline(server, args),
        "mem_get" => handle_get(server, args),
        "mem_context" => handle_context(server, args),
        _ => bail!("unknown memory tool: {name}"),
    }
}

fn handle_save(server: &mut McpServer, args: &Value) -> Result<Value> {
    let kind_raw = required_str(args, "kind")?;
    let kind: MemoryKind = kind_raw.parse()?;
    let related_files = string_array_arg(args, "related_files");
    let mut related_symbols = string_array_arg(args, "related_symbols");
    if related_symbols.is_empty()
        && !related_files.is_empty()
        && let Ok(engine) = server.ensure_graph()
    {
        related_symbols = engine.exported_symbols_for_files(&related_files, 8);
    }
    let input = ObservationInput {
        topic_key: optional_str(args, "topic_key").map(str::to_owned),
        kind,
        title: required_str(args, "title")?.to_owned(),
        what: required_str(args, "what")?.to_owned(),
        why: required_str(args, "why")?.to_owned(),
        location: required_str(args, "where")
            .or_else(|_| required_str(args, "location"))?
            .to_owned(),
        learned: required_str(args, "learned")?.to_owned(),
        related_files,
        related_symbols,
        ttl_seconds: args.get("ttl_seconds").and_then(Value::as_i64),
        quotes: args
            .get("quotes")
            .map(|q| serde_json::from_value(q.clone()))
            .transpose()
            .context("`quotes` must be an array of { file, text }")?
            .unwrap_or_default(),
    };

    let global = match optional_str(args, "scope").map(str::to_ascii_lowercase).as_deref() {
        None | Some("repo") => false,
        Some("global") => true,
        Some(other) => bail!(
            "invalid `scope` `{other}`: use `repo` (this repository, shared through Git) or              `global` (this machine, every repository)"
        ),
    };
    let note = global.then(|| global_refusal(server, &input)).flatten();
    let global = global && note.is_none();
    let saved = if global {
        let global = server.global_memory(true)?.context("no home directory for global memory")?;
        global.save(input)?
    } else {
        let cache_was_clean = server.chunks_cache_is_clean();
        let saved = server.ensure_memory_no_sync()?.save(input)?;
        if cache_was_clean {
            server.refresh_chunks_mtime();
        }
        saved
    };
    let mut result = json!({
        "saved": true,
        "observation": saved,
    });
    if let Some(note) = note {
        result["note"] = json!(note);
    }
    Ok(result)
}

/// Why a `scope: global` save belongs to this repository instead, as the note returned with it.
fn global_refusal(server: &McpServer, input: &ObservationInput) -> Option<String> {
    let config = AnvilConfig::load_or_default(server.repo_root()).unwrap_or_default();
    let view = Isolation::for_repo(server.repo_root(), &config);
    let texts = [
        input.title.as_str(),
        input.what.as_str(),
        input.why.as_str(),
        input.location.as_str(),
        input.learned.as_str(),
    ];
    project_bound_reason(&input.related_files, !input.quotes.is_empty(), &texts, &view)
        .map(|reason| kept_in_repo_note(&reason))
}

fn handle_search(server: &mut McpServer, args: &Value) -> Result<Value> {
    let query = args.get("query").and_then(Value::as_str).unwrap_or("");
    let kind = match optional_str(args, "kind") {
        Some(raw) => Some(raw.parse::<MemoryKind>()?),
        None => None,
    };
    let limit = args.get("limit").and_then(Value::as_u64).map_or(10, |l| l.clamp(1, 100) as usize);

    let repo = server.ensure_memory()?.search(query, kind, limit)?;
    let global = match server.global_memory(false)? {
        Some(engine) => engine.search(query, kind, limit)?,
        None => Vec::new(),
    };
    let hits = merge_hits(repo, global, limit);
    Ok(json!({
        "count": hits.len(),
        "hits": hits,
    }))
}

fn handle_timeline(server: &mut McpServer, args: &Value) -> Result<Value> {
    let id_or_topic = required_str(args, "id_or_topic")?;
    let before = args.get("before").and_then(Value::as_u64).map_or(5, |n| n.min(50) as usize);
    let after = args.get("after").and_then(Value::as_u64).map_or(5, |n| n.min(50) as usize);

    let mut entries = server.ensure_memory()?.timeline(id_or_topic, before, after)?;
    if entries.is_empty()
        && let Some(global) = server.global_memory(false)?
    {
        entries = global.timeline(id_or_topic, before, after)?;
    }
    Ok(json!({
        "count": entries.len(),
        "entries": entries,
    }))
}

fn handle_get(server: &mut McpServer, args: &Value) -> Result<Value> {
    let id = required_str(args, "id")?;
    let mem = server.ensure_memory()?;
    let mut obs = match mem.get(id)? {
        Some(found) => Some(found),
        None => mem.get_by_topic(id)?,
    };
    if obs.is_none()
        && let Some(global) = server.global_memory(false)?
    {
        obs = match global.get(id)? {
            Some(found) => Some(found),
            None => global.get_by_topic(id)?,
        };
    }
    match obs {
        Some(observation) => Ok(json!({ "found": true, "observation": observation })),
        None => Ok(json!({ "found": false, "id": id })),
    }
}

fn handle_context(server: &mut McpServer, args: &Value) -> Result<Value> {
    let max_tokens =
        args.get("max_tokens").and_then(Value::as_u64).map_or(800, |t| t.min(8000) as usize);
    // The global memory gets a third of the budget; the repository keeps the rest.
    let global_budget = max_tokens / 3;
    let mut hits = server.ensure_memory()?.session_context(max_tokens - global_budget)?;
    if let Some(global) = server.global_memory(false)? {
        hits.extend(global.session_context(global_budget)?);
    }
    Ok(json!({
        "count": hits.len(),
        "max_tokens": max_tokens,
        "hits": hits,
    }))
}

pub(crate) fn required_str<'a>(args: &'a Value, key: &str) -> Result<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .with_context(|| format!("missing or empty required string argument `{key}`"))
}

pub(crate) fn optional_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
}

pub(crate) fn string_array_arg(args: &Value, key: &str) -> Vec<String> {
    args.get(key)
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}
