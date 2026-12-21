//! Enforces the lookup order code graph -> docs -> code for every subject: a code search whose words
//! the agent has not looked up yet this turn is answered with the graph and docs results for them;
//! repeating it goes through.
//!
//! The agent looks words up with `search`, a `graph_*` tool, `context_pack`, a `code_exec` script
//! that calls one of them, or `anvil search|graph|docs search|context`; reading a concept under
//! `.harness/docs/` or outlining the whole repository covers every search. Searchers fed a file
//! list (`find | xargs grep`, `find -exec grep`, `gci | sls`) and `code_exec` scripts that only grep
//! are code searches too; searches of files the agent named and sentence-like text are not. A command
//! that does more than look (`git commit ... && grep ...`) is never refused for its search: the
//! results come as an advisory, since refusing it would lose the rest. The
//! terms live in `.harness/.state/search-cascade.json` and are cleared when the user sends a prompt
//! (`UserPromptSubmit`), not when the harness injects a notification.

mod detect;
mod state;
#[cfg(test)]
mod tests;

use std::path::Path;

use anvil_adapters::contract::{HookOutcome, InboxMessage, MessageLevel, NormalizedHookInput};
use anvil_adapters::inbox;
use anvil_core::config::AnvilConfig;
use anvil_core::config::search::SearchCascadeMode;
use anvil_docs::bundle;
use anvil_graph::store;
use anvil_mcp::search_cascade::{CascadeOptions, CascadeReport, CodeStage, cascade, render};

use super::error_log::log_hook_error;
use detect::{Call, SearchCall};

pub use state::clear_turn;

/// Token cap of the results quoted back in a denial.
const GUARD_TOKENS: usize = 600;
const SOURCE: &str = "anvil-search";
const REPEAT_HINT: &str = "Graph and docs were checked first; repeat the search if you still need the code. Look a new name up with the anvil `search` or `graph_read_symbol` tool before grepping for it.";

/// Answers a code search for words not looked up yet with graph and docs results (`enforce`), or
/// queues an advisory (`advise`, and any command that does more than search). Returns `None` to let the call through.
pub fn check_search_guard(
    root: &Path,
    config: &AnvilConfig,
    input: &NormalizedHookInput,
) -> Option<HookOutcome> {
    let mode = config.search.cascade;
    if mode == SearchCascadeMode::Off || !root.join(".harness").is_dir() {
        return None;
    }
    match detect::classify(root, input) {
        Call::Other => None,
        Call::Consult(terms) => {
            state::record(root, input, &terms);
            None
        }
        Call::Search(call) => guard_search(root, config, input, mode, &call),
    }
}

fn guard_search(
    root: &Path,
    config: &AnvilConfig,
    input: &NormalizedHookInput,
    mode: SearchCascadeMode,
    call: &SearchCall,
) -> Option<HookOutcome> {
    let words = detect::terms_of(&call.query);
    if state::covers(root, input, &words) {
        return None;
    }
    if !store::default_bin_path(root).is_file() && !bundle::has_bundles(root) {
        return None;
    }
    let opts =
        CascadeOptions { code: CodeStage::Skip, max_tokens: GUARD_TOKENS, ..Default::default() };
    let report = cascade(root, config, &call.query, &opts);
    state::record(root, input, &words);
    if report.found() == 0 {
        return None;
    }
    if mode == SearchCascadeMode::Advise || call.does_more {
        advise(root, &report);
        return None;
    }
    Some(HookOutcome::deny(denial(&report)))
}

fn denial(report: &CascadeReport) -> String {
    format!(
        "Search cascade (graph -> docs -> code): the graph and docs were looked up before the code.\n{}\n{REPEAT_HINT}",
        render(report)
    )
}

/// Queues a one-line advisory; `PreToolUse` output cannot carry context, so it is delivered with the
/// next `PostToolUse`.
fn advise(root: &Path, report: &CascadeReport) {
    let message = InboxMessage::new(SOURCE, MessageLevel::Info, advisory(report), None);
    if let Err(err) = inbox::push_messages(root, &[message]) {
        log_hook_error(root, "pre-tool-use:search-advisory", &err);
    }
}

fn advisory(report: &CascadeReport) -> String {
    let top = match (report.graph.hits.first(), report.docs.hits.first()) {
        (Some(hit), _) => format!("graph: {} at {}:{}", hit.label, hit.file, hit.line),
        (None, Some(doc)) => format!("docs: {}", doc.path),
        (None, None) => String::new(),
    };
    format!(
        "Search cascade: {} graph and {} docs hit(s) for \"{}\" ({top}); try `search` or `graph_read_symbol` before grep.",
        report.graph.hits.len(),
        report.docs.hits.len(),
        report.query
    )
}
