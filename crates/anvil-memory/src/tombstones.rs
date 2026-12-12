//! Tombstones: a forgotten memory leaves a record next to the chunks (`tombstones.jsonl`, shared
//! through Git like them) with when and why it was forgotten. Every sync applies them, so a copy
//! of the memory still sitting in another clone's chunks, or in an older chunk a branch brings
//! back, does not come back to life. Saving the topic again after the tombstone revives it.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

/// One forgotten memory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tombstone {
    /// Id or topic key of the forgotten memory.
    pub key: String,
    pub forgotten_at: i64,
    pub reason: String,
    pub author: String,
}

/// `tombstones.jsonl` beside the chunks directory.
pub fn path(chunks_dir: &Path) -> PathBuf {
    chunks_dir.parent().unwrap_or(chunks_dir).join("tombstones.jsonl")
}

/// Appends tombstones for `keys`.
pub fn append(
    chunks_dir: &Path,
    keys: &[String],
    reason: &str,
    author: &str,
    now_ms: i64,
) -> Result<()> {
    let path = path(chunks_dir);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .with_context(|| format!("failed to open {}", path.display()))?;
    for key in keys {
        let tomb = Tombstone {
            key: key.clone(),
            forgotten_at: now_ms,
            reason: reason.to_owned(),
            author: author.to_owned(),
        };
        writeln!(file, "{}", serde_json::to_string(&tomb)?)?;
    }
    Ok(())
}

/// Every readable tombstone; malformed lines are skipped.
pub fn load(chunks_dir: &Path) -> Vec<Tombstone> {
    fs::read_to_string(path(chunks_dir))
        .map(|raw| raw.lines().filter_map(|l| serde_json::from_str(l.trim()).ok()).collect())
        .unwrap_or_default()
}

/// Deletes the observations each tombstone covers that were not saved again after it.
pub fn apply(conn: &Connection, tombstones: &[Tombstone]) -> Result<usize> {
    let mut removed = 0usize;
    for tomb in tombstones {
        removed += conn.execute(
            "DELETE FROM observations WHERE (id = ?1 OR topic_key = ?1) AND updated_at <= ?2",
            params![tomb.key, tomb.forgotten_at],
        )?;
    }
    Ok(removed)
}
