//! Local-first persistent memory engine with SQLite FTS5, redaction, and Git chunks.

pub mod chunks;
pub mod model;
pub mod query;
pub mod quotes;
pub mod redactor;
pub mod review;
pub mod schema;
mod scoped;
pub mod staleness;
pub mod store;
pub mod tombstones;

use std::path::{Path, PathBuf};

use anvil_core::traits::SymbolFreshnessProvider;
use anyhow::Result;
use chrono::Utc;
use rusqlite::TransactionBehavior;

pub use model::{
    MemoryChunkRecord, MemoryKind, MemoryScope, Observation, ObservationInput, SearchHit,
    SourceQuote, StalenessUpdate, SyncStats, TimelineEntry,
};
use model::{derive_topic_key, normalize_rel_path};
pub use scoped::{
    belongs_elsewhere, global_memory_dir, kept_in_repo_note, merge_hits, project_bound_reason,
};
use store::MemoryStore;

const DEFAULT_SESSION_TTL_SECONDS: i64 = 7 * 24 * 60 * 60;

/// High-level facade combining SQLite FTS5 store, Git chunks, redactor, and staleness checks.
pub struct MemoryEngine {
    store: MemoryStore,
    chunks_dir: PathBuf,
    author: String,
    last_sync: SyncStats,
    scope: MemoryScope,
    /// The repository whose files source quotes name; `None` when the chunks do not live in a
    /// repository's `.harness/memory/chunks`.
    project_root: Option<PathBuf>,
    /// For the global memory read from a repository: that repository's boundary, so memories of
    /// other projects stay out of its searches and context (see [`scoped::belongs_elsewhere`]).
    view: Option<anvil_core::isolation::Isolation>,
}

impl MemoryEngine {
    /// Opens the repository memory engine at `.harness/.state/anvil.db` and `.harness/memory/chunks/`.
    pub fn open(project_root: &Path, author: impl Into<String>) -> Result<Self> {
        let db_path = project_root.join(".harness/.state/anvil.db");
        let chunks_dir = project_root.join(".harness/memory/chunks");
        Self::with_paths(&db_path, &chunks_dir, author)
    }

    /// Opens the repository memory engine without running initial chunk sync.
    pub fn open_without_sync(project_root: &Path, author: impl Into<String>) -> Result<Self> {
        let db_path = project_root.join(".harness/.state/anvil.db");
        let chunks_dir = project_root.join(".harness/memory/chunks");
        Self::with_paths_without_sync(&db_path, &chunks_dir, author)
    }

    /// Opens the memory engine using explicit SQLite DB and chunk directory paths, syncing chunks.
    pub fn with_paths(
        db_path: &Path,
        chunks_dir: &Path,
        author: impl Into<String>,
    ) -> Result<Self> {
        let mut engine = Self::with_paths_without_sync(db_path, chunks_dir, author)?;
        engine.sync()?;
        Ok(engine)
    }

    /// Opens the memory engine using explicit paths without syncing chunks.
    pub fn with_paths_without_sync(
        db_path: &Path,
        chunks_dir: &Path,
        author: impl Into<String>,
    ) -> Result<Self> {
        let store = MemoryStore::open(db_path)?;
        let project_root = chunks_dir
            .ends_with(".harness/memory/chunks")
            .then(|| chunks_dir.ancestors().nth(3).map(Path::to_path_buf))
            .flatten();
        Ok(Self {
            store,
            chunks_dir: chunks_dir.to_path_buf(),
            author: author.into(),
            last_sync: SyncStats::default(),
            scope: MemoryScope::Repo,
            project_root,
            view: None,
        })
    }

    /// Opens the user's global memory (`<home>/.anvil/memory`, or `$ANVIL_HOME/memory`), shared by
    /// every repository on this machine, syncing its chunks. `None` when no home can be found.
    pub fn open_global(author: impl Into<String>) -> Result<Option<Self>> {
        let Some(dir) = global_memory_dir() else {
            return Ok(None);
        };
        let mut engine = Self::with_paths(&dir.join("anvil.db"), &dir.join("chunks"), author)?;
        engine.scope = MemoryScope::Global;
        Ok(Some(engine))
    }

    /// Like [`MemoryEngine::open_global`] but `None` until a global memory was ever saved, so
    /// reading never creates `<home>/.anvil/memory`.
    pub fn open_global_existing(author: impl Into<String>) -> Result<Option<Self>> {
        match global_memory_dir() {
            Some(dir) if dir.join("anvil.db").is_file() || dir.join("chunks").is_dir() => {
                Self::open_global(author)
            }
            _ => Ok(None),
        }
    }

    /// Where this engine's memories live.
    pub fn scope(&self) -> MemoryScope {
        self.scope
    }

    /// Returns the statistics from the most recent chunk sync pass.
    pub fn last_sync_stats(&self) -> SyncStats {
        self.last_sync
    }

    /// Redacts, appends a Git chunk for permanent kinds, and upserts the observation in SQLite.
    pub fn save(&mut self, input: ObservationInput) -> Result<Observation> {
        let record = self.build_record(input)?;
        let chunk_meta = if record.kind == MemoryKind::Session {
            None
        } else {
            Some(chunks::append_record(&self.chunks_dir, &self.author, &record)?)
        };

        let chunk_filename = chunk_meta
            .as_ref()
            .and_then(|(p, _)| p.file_name().and_then(|n| n.to_str()).map(str::to_owned));
        let tx = self.store.conn_mut().transaction_with_behavior(TransactionBehavior::Immediate)?;
        let obs = MemoryStore::upsert_in_tx_with_chunk(&tx, &record, chunk_filename.as_deref())?;
        if let Some((chunk_path, hash)) = &chunk_meta
            && let Some(filename) = chunk_path.file_name().and_then(|n| n.to_str())
        {
            let (mtime_ns, byte_len) = chunks::file_mtime_and_len(chunk_path);
            MemoryStore::record_ingested_chunk_meta_in_tx(
                &tx,
                filename,
                hash,
                record.updated_at,
                mtime_ns,
                byte_len,
            )?;
        }
        tx.commit()?;

        match obs {
            Some(saved) => Ok(self.tag(saved)),
            None => self
                .get_by_topic(&record.topic_key)?
                .ok_or_else(|| anyhow::anyhow!("saved observation missing from store")),
        }
    }

    fn build_record(&self, input: ObservationInput) -> Result<MemoryChunkRecord> {
        let clean = redactor::redact_input(&input);
        let topic_key = clean
            .topic_key
            .filter(|k| !k.trim().is_empty())
            .unwrap_or_else(|| derive_topic_key(clean.kind, &clean.title));

        let now_ms = Utc::now().timestamp_millis();
        let existing = self.store.get_by_topic_key(&topic_key)?;
        let updated_at = match &existing {
            Some(prev) if prev.updated_at >= now_ms => prev.updated_at + 1,
            _ => now_ms,
        };
        let created_at = existing.as_ref().map_or(updated_at, |p| p.created_at);
        let id = existing.as_ref().map_or_else(|| ulid::Ulid::new().to_string(), |p| p.id.clone());

        let ttl_secs = match (clean.kind, clean.ttl_seconds) {
            (_, Some(secs)) => Some(secs),
            (MemoryKind::Session, None) => Some(DEFAULT_SESSION_TTL_SECONDS),
            _ => None,
        };
        let expires_at = ttl_secs.map(|s| updated_at + s.saturating_mul(1000));

        Ok(MemoryChunkRecord {
            id,
            topic_key,
            kind: clean.kind,
            title: clean.title,
            what: clean.what,
            why: clean.why,
            location: clean.location,
            learned: clean.learned,
            related_files: clean
                .related_files
                .iter()
                .map(|f| normalize_rel_path(f))
                .filter(|f| !f.is_empty())
                .collect(),
            related_symbols: clean.related_symbols,
            author: self.author.clone(),
            created_at,
            updated_at,
            expires_at,
            quotes: clean
                .quotes
                .into_iter()
                .map(|q| SourceQuote { file: normalize_rel_path(&q.file), text: q.text })
                .filter(|q| !q.file.is_empty() && !q.text.trim().is_empty())
                .collect(),
        })
    }

    /// Searches memory via FTS5 BM25 returning compact hits for progressive disclosure.
    pub fn search(
        &self,
        query_text: &str,
        kind: Option<MemoryKind>,
        limit: usize,
    ) -> Result<Vec<SearchHit>> {
        Ok(self.tag_hits(query::search(self.store.conn(), query_text, kind, limit)?))
    }

    /// Returns chronological neighborhood entries around an observation `id` or `topic_key`.
    pub fn timeline(
        &self,
        id_or_topic: &str,
        before: usize,
        after: usize,
    ) -> Result<Vec<TimelineEntry>> {
        query::timeline(self.store.conn(), id_or_topic, before, after)
    }

    /// Loads the full observation body by `id`.
    pub fn get(&self, id: &str) -> Result<Option<Observation>> {
        Ok(query::get(self.store.conn(), id)?.map(|o| self.tag(o)))
    }

    /// Loads the full observation body by `topic_key`.
    pub fn get_by_topic(&self, topic_key: &str) -> Result<Option<Observation>> {
        Ok(self.store.get_by_topic_key(topic_key)?.map(|o| self.tag(o)))
    }

    /// Returns compact session startup context within `max_tokens`.
    pub fn session_context(&self, max_tokens: usize) -> Result<Vec<SearchHit>> {
        let now_ms = Utc::now().timestamp_millis();
        Ok(self.tag_hits(query::session_context(self.store.conn(), max_tokens, now_ms)?))
    }

    /// The newest records linked to `file` through `related_files`, at most `limit`.
    pub fn linked_to_file(&self, file: &str, limit: usize) -> Result<Vec<SearchHit>> {
        let now_ms = Utc::now().timestamp_millis();
        Ok(self.tag_hits(query::linked_to_file(self.store.conn(), file, limit, now_ms)?))
    }

    /// Records linked to `symbol` through their `related_symbols`, newest first.
    pub fn linked_to_symbol(&self, symbol: &str, limit: usize) -> Result<Vec<SearchHit>> {
        let now_ms = Utc::now().timestamp_millis();
        Ok(self.tag_hits(query::linked_to_symbol(self.store.conn(), symbol, limit, now_ms)?))
    }

    /// Marks the observation with this engine's scope and, when its source quotes no longer hold,
    /// as stale with the reason.
    fn tag(&self, mut observation: Observation) -> Observation {
        observation.scope = self.scope;
        if self.scope == MemoryScope::Repo
            && let Some(root) = &self.project_root
            && let Some(reason) = quotes::broken_quote(root, &observation.quotes)
        {
            observation.freshness = anvil_core::traits::FreshnessState::Stale;
            observation.freshness_reason = Some(reason);
        }
        observation
    }

    fn tag_hits(&self, mut hits: Vec<SearchHit>) -> Vec<SearchHit> {
        for hit in &mut hits {
            hit.scope = self.scope;
        }
        if let Some(view) = &self.view {
            hits.retain(|hit| {
                query::get(self.store.conn(), &hit.id)
                    .ok()
                    .flatten()
                    .is_none_or(|obs| !scoped::belongs_elsewhere(&obs, view))
            });
        }
        hits
    }

    /// [`MemoryEngine::open_global_existing`] read from the repository at `root`: the memories of
    /// other projects stay out (see [`MemoryEngine::restrict_to`]).
    pub fn open_global_existing_in(
        author: impl Into<String>,
        root: &Path,
        config: &anvil_core::config::AnvilConfig,
    ) -> Result<Option<Self>> {
        Ok(Self::open_global_existing(author)?.map(|mut engine| {
            engine.restrict_to(anvil_core::isolation::Isolation::for_repo(root, config));
            engine
        }))
    }

    /// Reads this (global) memory from the repository `view` is the boundary of: searches,
    /// session context, and linked records leave out the memories of other projects.
    pub fn restrict_to(&mut self, view: anvil_core::isolation::Isolation) {
        self.view = Some(view);
    }

    /// Deletes the observation with this id or topic key from SQLite and from every chunk file.
    /// Git history still holds the old chunks; rewrite history to remove a leaked secret there.
    pub fn forget(&mut self, id_or_topic: &str) -> Result<usize> {
        self.forget_with_reason(id_or_topic, "forgotten")
    }

    /// Like [`MemoryEngine::forget`], leaving a tombstone with `reason` so other clones drop their
    /// copy on their next sync instead of bringing the memory back.
    pub fn forget_with_reason(&mut self, id_or_topic: &str, reason: &str) -> Result<usize> {
        let mut keys = vec![id_or_topic.to_owned()];
        if let Some(obs) = self.get(id_or_topic)?.or(self.get_by_topic(id_or_topic)?) {
            keys = vec![obs.id, obs.topic_key];
        }
        tombstones::append(
            &self.chunks_dir,
            &keys,
            reason,
            &self.author,
            Utc::now().timestamp_millis(),
        )?;
        let removed = chunks::forget_records(&self.chunks_dir, id_or_topic)?;
        let deleted = self
            .store
            .conn()
            .execute("DELETE FROM observations WHERE id = ?1 OR topic_key = ?1", [id_or_topic])?;
        self.sync()?;
        Ok(removed.max(deleted))
    }

    /// Re-syncs any newly arrived Git chunks into SQLite idempotently.
    pub fn sync(&mut self) -> Result<SyncStats> {
        let stats = chunks::sync_chunks(&self.chunks_dir, &mut self.store)?;
        let tombs = tombstones::load(&self.chunks_dir);
        if !tombs.is_empty() {
            tombstones::apply(self.store.conn(), &tombs)?;
        }
        self.last_sync = stats;
        Ok(stats)
    }

    /// Evaluates linked observations against a `SymbolFreshnessProvider` (e.g. `anvil-graph`).
    pub fn check_staleness(
        &mut self,
        provider: &dyn SymbolFreshnessProvider,
    ) -> Result<Vec<StalenessUpdate>> {
        staleness::evaluate_staleness(&mut self.store, provider)
    }

    /// Lists the records of a repository's memory that need another look (see [`review`]).
    pub fn review(&self, commits: &review::Commits) -> Result<review::Review> {
        let root = self.project_root.as_deref().unwrap_or(Path::new("."));
        Ok(review::review(&self.store.list_all()?, root, commits))
    }

    /// Fast PostToolUse invalidation marking observations tied to `changed_files` as `NeedsVerification`.
    pub fn mark_files_changed(&mut self, changed_files: &[String]) -> Result<usize> {
        self.store.mark_files_changed(changed_files)
    }

    /// Cleans up expired `Session` observations using the current wall-clock timestamp.
    pub fn cleanup_expired_sessions(&mut self) -> Result<usize> {
        self.cleanup_expired_sessions_at(Utc::now().timestamp_millis())
    }

    /// Cleans up expired `Session` observations as of `now_ms`.
    pub fn cleanup_expired_sessions_at(&mut self, now_ms: i64) -> Result<usize> {
        self.store.delete_expired_sessions(now_ms)
    }
}
