//! SQL row mapping and write helpers for `MemoryStore`.

use anvil_core::traits::FreshnessState;
use anyhow::Result;
use rusqlite::{OptionalExtension, Row, Transaction, params};

use crate::model::{MemoryChunkRecord, MemoryKind, MemoryScope, Observation};

pub(crate) const OBS_COLUMNS: &str = "id, topic_key, kind, title, what, why, location, learned,
    related_files, related_symbols, freshness, freshness_reason,
    author, created_at, updated_at, expires_at, quotes";

pub(crate) fn find_topic_meta_in_tx(
    tx: &Transaction<'_>,
    topic_key: &str,
) -> Result<Option<(String, i64, i64)>> {
    let mut stmt = tx.prepare_cached(
        "SELECT id, created_at, updated_at FROM observations WHERE topic_key = ?1",
    )?;
    Ok(stmt.query_row([topic_key], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?))).optional()?)
}

pub(crate) fn insert_observation_row(
    tx: &Transaction<'_>,
    record: &MemoryChunkRecord,
    files_json: &str,
    symbols_json: &str,
    chunk_filename: Option<&str>,
) -> Result<()> {
    let mut stmt = tx.prepare_cached(
        "INSERT INTO observations (
             id, topic_key, kind, title, what, why, location, learned,
             related_files, related_symbols, freshness, freshness_reason,
             author, created_at, updated_at, expires_at, chunk_filename, quotes
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'fresh', NULL, ?11, ?12, ?13, ?14, ?15, ?16)",
    )?;
    let quotes_json = serde_json::to_string(&record.quotes)?;
    stmt.execute(params![
        record.id,
        record.topic_key,
        record.kind.as_str(),
        record.title,
        record.what,
        record.why,
        record.location,
        record.learned,
        files_json,
        symbols_json,
        record.author,
        record.created_at,
        record.updated_at,
        record.expires_at,
        chunk_filename,
        quotes_json,
    ])?;
    Ok(())
}

pub(crate) fn update_observation_row(
    tx: &Transaction<'_>,
    existing_id: &str,
    record: &MemoryChunkRecord,
    files_json: &str,
    symbols_json: &str,
    min_created: i64,
    chunk_filename: Option<&str>,
) -> Result<()> {
    let mut stmt = tx.prepare_cached(
        "UPDATE observations
         SET kind = ?1, title = ?2, what = ?3, why = ?4, location = ?5,
             learned = ?6, related_files = ?7, related_symbols = ?8,
             freshness = 'fresh', freshness_reason = NULL,
             author = ?9, created_at = ?10, updated_at = ?11, expires_at = ?12,
             chunk_filename = COALESCE(?13, chunk_filename), quotes = ?15
         WHERE id = ?14",
    )?;
    let quotes_json = serde_json::to_string(&record.quotes)?;
    stmt.execute(params![
        record.kind.as_str(),
        record.title,
        record.what,
        record.why,
        record.location,
        record.learned,
        files_json,
        symbols_json,
        record.author,
        min_created,
        record.updated_at,
        record.expires_at,
        chunk_filename,
        existing_id,
        quotes_json,
    ])?;
    Ok(())
}

pub(crate) fn sync_observation_files(
    tx: &Transaction<'_>,
    obs_id: &str,
    files: &[String],
) -> Result<()> {
    let mut del_stmt =
        tx.prepare_cached("DELETE FROM observation_files WHERE observation_id = ?1")?;
    del_stmt.execute([obs_id])?;
    let mut ins_stmt = tx.prepare_cached(
        "INSERT OR IGNORE INTO observation_files (observation_id, file_path) VALUES (?1, ?2)",
    )?;
    for file in files {
        ins_stmt.execute(params![obs_id, file])?;
    }
    Ok(())
}

pub(crate) fn record_ingested_chunk_in_tx(
    tx: &Transaction<'_>,
    filename: &str,
    blake3_hash: &str,
    ingested_at: i64,
    mtime_ns: i64,
    byte_len: i64,
) -> Result<()> {
    let mut stmt = tx.prepare_cached(
        "INSERT INTO ingested_chunks (filename, blake3_hash, ingested_at, mtime_ns, byte_len)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(filename) DO UPDATE SET
             blake3_hash = excluded.blake3_hash,
             ingested_at = excluded.ingested_at,
             mtime_ns = excluded.mtime_ns,
             byte_len = excluded.byte_len",
    )?;
    stmt.execute(params![filename, blake3_hash, ingested_at, mtime_ns, byte_len])?;
    Ok(())
}

pub(crate) fn delete_removed_chunk_in_tx(tx: &Transaction<'_>, filename: &str) -> Result<usize> {
    let mut obs_stmt = tx.prepare_cached("DELETE FROM observations WHERE chunk_filename = ?1")?;
    let removed = obs_stmt.execute([filename])?;
    let mut chunk_stmt = tx.prepare_cached("DELETE FROM ingested_chunks WHERE filename = ?1")?;
    chunk_stmt.execute([filename])?;
    Ok(removed)
}

pub(crate) fn delete_expired_observations_in_tx(
    tx: &Transaction<'_>,
    now_ms: i64,
) -> Result<usize> {
    let mut stmt = tx.prepare_cached(
        "DELETE FROM observations WHERE expires_at IS NOT NULL AND expires_at <= ?1",
    )?;
    Ok(stmt.execute([now_ms])?)
}

pub(crate) fn freshness_to_str(state: FreshnessState) -> &'static str {
    match state {
        FreshnessState::Fresh => "fresh",
        FreshnessState::NeedsVerification => "needs_verification",
        FreshnessState::Stale => "stale",
    }
}

pub(crate) fn parse_freshness(raw: &str) -> FreshnessState {
    match raw {
        "needs_verification" => FreshnessState::NeedsVerification,
        "stale" => FreshnessState::Stale,
        _ => FreshnessState::Fresh,
    }
}

pub(crate) fn row_to_observation(row: &Row<'_>) -> rusqlite::Result<Observation> {
    let kind_raw: String = row.get(2)?;
    let files_raw: String = row.get(8)?;
    let symbols_raw: String = row.get(9)?;
    let freshness_raw: String = row.get(10)?;
    Ok(Observation {
        id: row.get(0)?,
        topic_key: row.get(1)?,
        kind: kind_raw.parse().unwrap_or(MemoryKind::Decision),
        title: row.get(3)?,
        what: row.get(4)?,
        why: row.get(5)?,
        location: row.get(6)?,
        learned: row.get(7)?,
        related_files: serde_json::from_str(&files_raw).unwrap_or_default(),
        related_symbols: serde_json::from_str(&symbols_raw).unwrap_or_default(),
        freshness: parse_freshness(&freshness_raw),
        freshness_reason: row.get(11)?,
        author: row.get(12)?,
        created_at: row.get(13)?,
        updated_at: row.get(14)?,
        expires_at: row.get(15)?,
        scope: MemoryScope::Repo,
        quotes: row
            .get::<_, Option<String>>(16)?
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default(),
    })
}
