//! `anvil mem review`: the records worth another look, for an agent or a person to settle.

use std::path::Path;

use anvil_core::git::commit_times;
use anvil_memory::MemoryEngine;
use anvil_memory::review::{Commits, Review};
use anyhow::Result;

/// Records listed of each kind without `--all`.
const SHOWN: usize = 10;

pub(super) fn execute(root: &Path, mem: &MemoryEngine, all: bool, json: bool) -> Result<()> {
    // Outside Git the review still checks quotes, links, and repetition.
    let times = commit_times(root).unwrap_or_default();
    let review = mem.review(&Commits { all: times.all, by_file: times.by_file })?;
    if json {
        println!("{}", serde_json::to_string_pretty(&review)?);
        return Ok(());
    }
    print(&review, if all { usize::MAX } else { SHOWN });
    Ok(())
}

fn print(review: &Review, shown: usize) {
    println!("memory review: {} decisions, gotchas and domain facts", review.checked);
    let behind: Vec<String> = review
        .left_behind
        .iter()
        .map(|found| format!("{} - {}\n    {}", found.topic_key, found.title, found.why))
        .collect();
    list("the code moved on", &behind, shown);
    let repeated: Vec<String> = review
        .repeated
        .iter()
        .map(|pair| format!("{} ~ {} ({}% of the words)", pair.topic_key, pair.other, pair.common))
        .collect();
    list("may say the same", &repeated, shown);
    list("linked to nothing that shows when they stop being true", &review.unlinked, shown);
    if behind.is_empty() && repeated.is_empty() && review.unlinked.is_empty() {
        println!("nothing to look at");
        return;
    }
    println!(
        "\nFor each one: read it (`anvil mem get <key>`) and the code. Still true: save it again under its key, with a quote of the line it rests on. Not true: correct it, or `anvil mem forget <key> --reason <why>`. Two that say the same: merge them into one key and forget the other."
    );
}

fn list(what: &str, records: &[String], shown: usize) {
    if records.is_empty() {
        return;
    }
    println!("\n{what} ({}):", records.len());
    for record in records.iter().take(shown) {
        println!("  {record}");
    }
    if records.len() > shown {
        println!("  ... {} more (--all)", records.len() - shown);
    }
}
