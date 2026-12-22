//! `anvil mem`: persistent FTS5 memory CLI with progressive disclosure and staleness check.

mod review;

use std::path::Path;

use anvil_core::config::AnvilConfig;
use anvil_graph::CodeGraphEngine;
use anvil_memory::{
    MemoryEngine, MemoryKind, Observation, ObservationInput, SearchHit, merge_hits,
};
use anvil_tasks::{resolve_author, resolve_author_fast};
use anyhow::{Context, Result};

use crate::cli::subcmds::{MemSaveArgs, MemSubcmd};

/// Executes `anvil mem <subcommand>`.
pub fn execute(root: &Path, sub: MemSubcmd) -> Result<()> {
    let author = match &sub {
        MemSubcmd::Save(_) => resolve_author(root),
        _ => resolve_author_fast(root),
    }
    .unwrap_or_else(|_| "cli".to_owned());
    let global = open_global_for(root, &sub, &author)?;
    let mut mem = MemoryEngine::open_without_sync(root, author)?;

    match sub {
        MemSubcmd::Save(args) if args.global => match global_save_refusal(root, &args) {
            Some(note) => {
                println!("note: {note}");
                cmd_save(root, &mut mem, *args)?;
            }
            None => {
                let mut global = global.context("global memory not open")?;
                cmd_save(root, &mut global, *args)?;
            }
        },
        MemSubcmd::Save(args) => cmd_save(root, &mut mem, *args)?,
        MemSubcmd::Search { query, kind, limit } => {
            let _ = mem.sync();
            cmd_search(&mem, global.as_ref(), &query, kind.as_deref(), limit)?;
        }
        MemSubcmd::Timeline { id_or_topic, before, after } => {
            let _ = mem.sync();
            cmd_timeline(&mem, global.as_ref(), &id_or_topic, before, after)?;
        }
        MemSubcmd::Get { id } => {
            let _ = mem.sync();
            cmd_get(&mem, global.as_ref(), &id)?;
        }
        MemSubcmd::Context { max_tokens } => {
            let _ = mem.sync();
            cmd_context(&mem, global.as_ref(), max_tokens)?;
        }
        MemSubcmd::Sync => {
            let done = mem.sync()?;
            let (files, taken) = (done.files_scanned, done.files_ingested);
            let (applied, skipped) = (done.records_applied, done.records_skipped);
            println!(
                "memory sync: scanned={files} ingested={taken} applied={applied} skipped={skipped}"
            );
        }
        MemSubcmd::Forget { id_or_topic, reason, global: is_global } => {
            cmd_forget(&mut mem, global, &id_or_topic, &reason, is_global)?;
        }
        MemSubcmd::CheckStale => {
            let _ = mem.sync();
            cmd_check_stale(root, &mut mem)?;
        }
        MemSubcmd::Review { all, json } => {
            let _ = mem.sync();
            review::execute(root, &mem, all, json)?;
        }
        MemSubcmd::Cleanup => {
            let deleted = mem.cleanup_expired_sessions()?;
            println!("cleaned up {deleted} expired session observation(s)");
        }
    }
    Ok(())
}

/// Why a `--global` save belongs to this repository instead (see `anvil_memory::project_bound_reason`).
fn global_save_refusal(root: &Path, args: &MemSaveArgs) -> Option<String> {
    let config = AnvilConfig::load_or_default(root).unwrap_or_default();
    let view = anvil_core::isolation::Isolation::for_repo(root, &config);
    let texts = [
        args.title.as_str(),
        args.what.as_str(),
        args.why.as_str(),
        args.location.as_str(),
        args.learned.as_str(),
    ];
    anvil_memory::project_bound_reason(&args.files, !args.quotes.is_empty(), &texts, &view)
        .map(|reason| anvil_memory::kept_in_repo_note(&reason))
}

/// The global memory a subcommand needs: created to write to it, only if it exists to read it.
fn open_global_for(root: &Path, sub: &MemSubcmd, author: &str) -> Result<Option<MemoryEngine>> {
    match sub {
        MemSubcmd::Save(args) if args.global => {
            let engine = MemoryEngine::open_global(author)?;
            Ok(Some(engine.context("no home directory for global memory")?))
        }
        MemSubcmd::Forget { global: true, .. } => {
            let engine = MemoryEngine::open_global(author)?;
            Ok(Some(engine.context("no home directory for global memory")?))
        }
        MemSubcmd::Search { .. }
        | MemSubcmd::Timeline { .. }
        | MemSubcmd::Get { .. }
        | MemSubcmd::Context { .. } => {
            let config = AnvilConfig::load_or_default(root).unwrap_or_default();
            MemoryEngine::open_global_existing_in(author, root, &config)
        }
        _ => Ok(None),
    }
}

fn cmd_save(root: &Path, mem: &mut MemoryEngine, args: MemSaveArgs) -> Result<()> {
    let MemSaveArgs {
        kind,
        title,
        what,
        why,
        location,
        learned,
        topic_key,
        files,
        symbols,
        ttl,
        quotes,
        global: _,
    } = args;
    let resolved_symbols = if symbols.is_empty() && !files.is_empty() {
        infer_symbols_from_graph(root, &files)
    } else {
        symbols
    };
    let obs = mem.save(ObservationInput {
        topic_key,
        kind: kind.parse()?,
        title,
        what,
        why,
        location,
        learned,
        related_files: files,
        related_symbols: resolved_symbols,
        ttl_seconds: ttl,
        quotes: parse_quotes(&quotes)?,
    })?;
    println!(
        "saved memory id={} topic_key={} kind={} scope={:?} symbols={}",
        obs.id,
        obs.topic_key,
        obs.kind,
        obs.scope,
        obs.related_symbols.len()
    );
    Ok(())
}

fn infer_symbols_from_graph(root: &Path, files: &[String]) -> Vec<String> {
    let Ok(cfg) = AnvilConfig::load_or_default(root) else {
        return Vec::new();
    };
    CodeGraphEngine::load_cached(root, cfg)
        .map(|engine| engine.exported_symbols_for_files(files, 8))
        .unwrap_or_default()
}

fn cmd_search(
    mem: &MemoryEngine,
    global: Option<&MemoryEngine>,
    query: &str,
    kind: Option<&str>,
    limit: usize,
) -> Result<()> {
    let parsed_kind = kind.map(str::parse::<MemoryKind>).transpose()?;
    let repo = mem.search(query, parsed_kind, limit)?;
    let global_hits = match global {
        Some(engine) => engine.search(query, parsed_kind, limit)?,
        None => Vec::new(),
    };
    let hits = merge_hits(repo, global_hits, limit);
    if hits.is_empty() {
        println!("no memory hits for `{query}`");
        return Ok(());
    }
    for hit in hits {
        println!(
            "[{}]{} {} (id={} topic={} freshness={:?}) - {}",
            hit.kind,
            scope_tag(&hit),
            hit.title,
            hit.id,
            hit.topic_key,
            hit.freshness,
            hit.snippet
        );
    }
    Ok(())
}

fn scope_tag(hit: &SearchHit) -> &'static str {
    if hit.scope.is_repo() { "" } else { "[global]" }
}

fn cmd_timeline(
    mem: &MemoryEngine,
    global: Option<&MemoryEngine>,
    id_or_topic: &str,
    before: usize,
    after: usize,
) -> Result<()> {
    let mut entries = mem.timeline(id_or_topic, before, after)?;
    if entries.is_empty()
        && let Some(engine) = global
    {
        entries = engine.timeline(id_or_topic, before, after)?;
    }
    if entries.is_empty() {
        println!("no timeline entries for `{id_or_topic}`");
        return Ok(());
    }
    for e in entries {
        let marker = if e.is_anchor { "*" } else { " " };
        println!("{marker} [{}] {} ({}) freshness={:?}", e.kind, e.title, e.id, e.freshness);
    }
    Ok(())
}

fn find(mem: &MemoryEngine, id: &str) -> Result<Option<Observation>> {
    match mem.get(id)? {
        Some(found) => Ok(Some(found)),
        None => mem.get_by_topic(id),
    }
}

fn cmd_get(mem: &MemoryEngine, global: Option<&MemoryEngine>, id: &str) -> Result<()> {
    let mut obs = find(mem, id)?;
    if obs.is_none()
        && let Some(engine) = global
    {
        obs = find(engine, id)?;
    }
    let Some(obs) = obs else {
        println!("memory `{id}` not found");
        return Ok(());
    };
    println!("{}", serde_json::to_string_pretty(&obs)?);
    Ok(())
}

fn cmd_context(mem: &MemoryEngine, global: Option<&MemoryEngine>, max_tokens: usize) -> Result<()> {
    let global_budget = if global.is_some() { max_tokens / 3 } else { 0 };
    let mut hits = mem.session_context(max_tokens - global_budget)?;
    if let Some(engine) = global {
        hits.extend(engine.session_context(global_budget)?);
    }
    println!("session context ({} hits, budget={max_tokens} tokens):", hits.len());
    for hit in hits {
        println!(
            "- [{}][{:?}]{} {} ({}) - {}",
            hit.kind,
            hit.freshness,
            scope_tag(&hit),
            hit.title,
            hit.id,
            hit.snippet
        );
    }
    Ok(())
}

fn cmd_check_stale(root: &Path, mem: &mut MemoryEngine) -> Result<()> {
    let cfg = AnvilConfig::load_or_default(root)?;
    let engine = CodeGraphEngine::load_or_build(root, cfg)?;
    let updates = mem.check_staleness(&engine)?;
    println!("staleness check: {} transition(s)", updates.len());
    for u in updates {
        println!(
            "  {} ({}): {:?} -> {:?} ({})",
            u.topic_key,
            u.id,
            u.previous,
            u.current,
            u.reason.as_deref().unwrap_or("ok")
        );
    }
    Ok(())
}

/// Parses `--quote FILE::TEXT` values.
fn parse_quotes(raw: &[String]) -> Result<Vec<anvil_memory::SourceQuote>> {
    raw.iter()
        .map(|q| {
            let (file, text) = q
                .split_once("::")
                .ok_or_else(|| anyhow::anyhow!("--quote `{q}` must be FILE::TEXT"))?;
            Ok(anvil_memory::SourceQuote { file: file.trim().to_owned(), text: text.to_owned() })
        })
        .collect()
}

/// Forgets a record from the repository's memory or, with `is_global`, the user's global one,
/// leaving a tombstone.
fn cmd_forget(
    mem: &mut MemoryEngine,
    global: Option<MemoryEngine>,
    id_or_topic: &str,
    reason: &str,
    is_global: bool,
) -> Result<()> {
    if is_global {
        let removed =
            global.context("global memory not open")?.forget_with_reason(id_or_topic, reason)?;
        println!("forgot {removed} global record(s) for `{id_or_topic}`");
    } else {
        let removed = mem.forget_with_reason(id_or_topic, reason)?;
        println!(
            "forgot {removed} record(s) for `{id_or_topic}` and left a tombstone; commit the chunk \
             and tombstone changes, and rewrite git history if the record held a secret"
        );
    }
    Ok(())
}
