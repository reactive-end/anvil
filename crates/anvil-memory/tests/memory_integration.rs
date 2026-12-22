//! Integration tests for `anvil-memory`: FTS5, upserts, redaction, Git chunks, staleness, TTL.

use std::fs;
use std::time::Instant;

use anvil_core::traits::{FreshnessReport, FreshnessState, SymbolFreshnessProvider};
use anvil_memory::redactor::redact_text;
use anvil_memory::{MemoryChunkRecord, MemoryEngine, MemoryKind, ObservationInput};
use tempfile::TempDir;

struct MockFreshnessProvider {
    changed_files: Vec<String>,
    missing_symbols: Vec<String>,
}

impl SymbolFreshnessProvider for MockFreshnessProvider {
    fn check_freshness(
        &self,
        related_files: &[String],
        related_symbols: &[String],
    ) -> anyhow::Result<FreshnessReport> {
        for sym in related_symbols {
            if self.missing_symbols.contains(sym) {
                return Ok(FreshnessReport {
                    state: FreshnessState::Stale,
                    reason: Some(format!("symbol removed: {sym}")),
                });
            }
        }
        for file in related_files {
            if self.changed_files.contains(file) {
                return Ok(FreshnessReport {
                    state: FreshnessState::NeedsVerification,
                    reason: Some(format!("file modified: {file}")),
                });
            }
        }
        Ok(FreshnessReport { state: FreshnessState::Fresh, reason: None })
    }
}

fn sample_input(kind: MemoryKind, topic: &str, title: &str, what: &str) -> ObservationInput {
    let mut input = ObservationInput::new(
        kind,
        title,
        what,
        "Preserve deterministic architectural constraints",
        "crates/anvil-memory/src/store.rs",
        "FTS5 virtual table stays synchronized via triggers",
    );
    input.topic_key = Some(topic.to_owned());
    input
}

#[test]
fn fts5_bm25_progressive_disclosure_under_5ms() {
    let tmp = TempDir::new().expect("tempdir");
    let mut engine = MemoryEngine::open(tmp.path(), "alice").expect("open engine");

    for idx in 0..40 {
        let topic = format!("topic-{idx}");
        let title = if idx == 27 {
            "SQLite WAL FTS5 BM25 indexing strategy".to_owned()
        } else {
            format!("Unrelated subsystem note {idx}")
        };
        let what = if idx == 27 {
            "Use bundled rusqlite with FTS5 porter tokenizer for sub-millisecond BM25 search"
                .to_owned()
        } else {
            format!("Routine configuration record number {idx} for build cache")
        };
        engine.save(sample_input(MemoryKind::Decision, &topic, &title, &what)).expect("save obs");
    }

    let start = Instant::now();
    let hits = engine.search("rusqlite FTS5 BM25", Some(MemoryKind::Decision), 5).expect("search");
    let elapsed = start.elapsed();

    assert!(!hits.is_empty(), "expected BM25 search hits");
    assert_eq!(hits[0].topic_key, "topic-27");
    assert!(elapsed.as_millis() < 5, "FTS5 search took {:?}, expected < 5ms", elapsed);

    let full = engine.get(&hits[0].id).expect("get").expect("obs exists");
    assert!(full.learned.contains("triggers"));
    assert_eq!(full.why, "Preserve deterministic architectural constraints");

    let tl = engine.timeline(&hits[0].id, 2, 2).expect("timeline");
    assert!(tl.iter().any(|e| e.id == hits[0].id && e.is_anchor));

    let ctx = engine.session_context(200).expect("session context");
    assert!(!ctx.is_empty());
}

#[test]
fn topic_key_upsert_updates_without_duplicates() {
    let tmp = TempDir::new().expect("tempdir");
    let mut engine = MemoryEngine::open(tmp.path(), "alice").expect("open engine");

    let first = engine
        .save(sample_input(
            MemoryKind::Decision,
            "auth/jwt-rotation",
            "JWT Rotation v1",
            "Rotate signing keys every 30 days",
        ))
        .expect("first save");

    let second = engine
        .save(sample_input(
            MemoryKind::Decision,
            "auth/jwt-rotation",
            "JWT Rotation v2",
            "Rotate signing keys every 7 days using KMS",
        ))
        .expect("second save");

    assert_eq!(first.id, second.id);
    assert_eq!(second.title, "JWT Rotation v2");

    let hits = engine.search("JWT Rotation", None, 10).expect("search");
    assert_eq!(hits.len(), 1, "upsert must not create duplicate rows");
    assert_eq!(hits[0].title, "JWT Rotation v2");
}

#[test]
fn redactor_strips_private_blocks_and_secrets_everywhere() {
    let tmp = TempDir::new().expect("tempdir");
    let mut engine = MemoryEngine::open(tmp.path(), "sec-tester").expect("open engine");

    let mut input = sample_input(
        MemoryKind::Gotcha,
        "env/secrets-gotcha",
        "CI Auth <private>super-secret-inline</private> Config",
        "Token ghp_AbCdEfGhIjKlMnOpQrStUvWxYz123456 and AKIA1234567890ABCDEF",
    );
    input.why = "Bearer eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0In0.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c".to_owned();
    input.learned = "postgres://admin:UltraSecretPass99@db.internal:5432/app\n<private>\nTOP_SECRET_BLOCK\n</private>".to_owned();

    let saved = engine.save(input).expect("save redacted");

    let forbidden = [
        "super-secret-inline",
        "TOP_SECRET_BLOCK",
        "<private>",
        "ghp_AbCdEfGhIjKlMnOpQrStUvWxYz123456",
        "AKIA1234567890ABCDEF",
        "SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c",
        "UltraSecretPass99",
    ];

    for secret in forbidden {
        assert!(!saved.title.contains(secret), "leaked in title: {secret}");
        assert!(!saved.what.contains(secret), "leaked in what: {secret}");
        assert!(!saved.why.contains(secret), "leaked in why: {secret}");
        assert!(!saved.learned.contains(secret), "leaked in learned: {secret}");
    }

    let chunks_dir = tmp.path().join(".harness/memory/chunks");
    for entry in fs::read_dir(&chunks_dir).expect("read chunks dir") {
        let raw_chunk = fs::read_to_string(entry.expect("entry").path()).expect("read chunk");
        for secret in forbidden {
            assert!(!raw_chunk.contains(secret), "leaked in chunk file: {secret}");
        }
    }

    let db_obs = engine.get(&saved.id).expect("get").expect("exists");
    for secret in forbidden {
        assert!(!db_obs.what.contains(secret));
        assert!(!db_obs.why.contains(secret));
        assert!(!db_obs.learned.contains(secret));
    }
}

#[test]
fn multi_author_chunk_sync_is_conflict_free_and_idempotent() {
    let repo_a = TempDir::new().expect("repo_a");
    let repo_b = TempDir::new().expect("repo_b");
    let merged_repo = TempDir::new().expect("merged_repo");

    let mut eng_a = MemoryEngine::open(repo_a.path(), "alice").expect("alice");
    let mut eng_b = MemoryEngine::open(repo_b.path(), "bob").expect("bob");

    eng_a
        .save(sample_input(
            MemoryKind::Domain,
            "billing/tax-rounding",
            "Tax Rounding Rule",
            "Round VAT half-even at invoice line level",
        ))
        .expect("alice save");
    eng_b
        .save(sample_input(
            MemoryKind::Gotcha,
            "android/gradle-daemon",
            "Gradle OOM Gotcha",
            "Set org.gradle.jvmargs=-Xmx4g on CI runners",
        ))
        .expect("bob save");

    let merged_chunks = merged_repo.path().join(".harness/memory/chunks");
    fs::create_dir_all(&merged_chunks).expect("mkdir chunks");

    for dir in
        [repo_a.path().join(".harness/memory/chunks"), repo_b.path().join(".harness/memory/chunks")]
    {
        for entry in fs::read_dir(dir).expect("read dir") {
            let src = entry.expect("entry").path();
            let dst = merged_chunks.join(src.file_name().expect("filename"));
            fs::copy(src, dst).expect("copy chunk");
        }
    }

    let mut fresh_engine = MemoryEngine::open(merged_repo.path(), "ci").expect("fresh open");
    assert!(fresh_engine.get_by_topic("billing/tax-rounding").expect("a").is_some());
    assert!(fresh_engine.get_by_topic("android/gradle-daemon").expect("b").is_some());

    let resync = fresh_engine.sync().expect("idempotent resync");
    assert_eq!(resync.files_scanned, 2);
    assert_eq!(resync.files_ingested, 0);
    assert_eq!(resync.records_applied, 0);
}

#[test]
fn staleness_provider_and_changed_files_mark_linked_observations() {
    let tmp = TempDir::new().expect("tempdir");
    let mut engine = MemoryEngine::open(tmp.path(), "alice").expect("open");

    let mut obs_file = sample_input(
        MemoryKind::Decision,
        "ui/button-props",
        "Button Props Contract",
        "Button expects variant=primary|ghost",
    );
    obs_file.related_files = vec!["src/components/Button.tsx".to_owned()];

    let mut obs_sym = sample_input(
        MemoryKind::Domain,
        "core/pricing-fn",
        "Pricing Engine",
        "calculateTotal applies tiered discounts",
    );
    obs_sym.related_symbols = vec!["calculateTotal".to_owned()];

    let saved_file = engine.save(obs_file).expect("save file obs");
    let saved_sym = engine.save(obs_sym).expect("save sym obs");

    let provider = MockFreshnessProvider {
        changed_files: vec!["src/components/Button.tsx".to_owned()],
        missing_symbols: vec!["calculateTotal".to_owned()],
    };
    let updates = engine.check_staleness(&provider).expect("check staleness");
    assert_eq!(updates.len(), 2);

    let reloaded_file = engine.get(&saved_file.id).expect("get").expect("exists");
    let reloaded_sym = engine.get(&saved_sym.id).expect("get").expect("exists");
    assert_eq!(reloaded_file.freshness, FreshnessState::NeedsVerification);
    assert_eq!(reloaded_sym.freshness, FreshnessState::Stale);

    let mut obs_fast = sample_input(
        MemoryKind::Gotcha,
        "api/client-retry",
        "Client Retry",
        "Keep idempotency key header",
    );
    obs_fast.related_files = vec!["./src/api/client.ts".to_owned()];
    let saved_fast = engine.save(obs_fast).expect("save fast");

    let changed =
        engine.mark_files_changed(&["src\\api\\client.ts".to_owned()]).expect("mark files changed");
    assert_eq!(changed, 1);
    let reloaded_fast = engine.get(&saved_fast.id).expect("get").expect("exists");
    assert_eq!(reloaded_fast.freshness, FreshnessState::NeedsVerification);

    let settled = MockFreshnessProvider { changed_files: Vec::new(), missing_symbols: Vec::new() };
    engine.check_staleness(&settled).expect("check again");
    let state = |id: &str| engine.get(id).expect("get").expect("exists").freshness;
    assert_eq!(state(&saved_fast.id), FreshnessState::NeedsVerification, "nobody read it again");
    assert_eq!(state(&saved_sym.id), FreshnessState::Fresh, "its symbol is back");
}

#[test]
fn linked_to_file_lists_lessons_before_session_notes_newest_first() {
    let tmp = TempDir::new().expect("tempdir");
    let mut engine = MemoryEngine::open(tmp.path(), "alice").expect("open");
    let mut work = sample_input(MemoryKind::Session, "session:task:T-1", "T-1 done", "Retries");
    work.related_files = vec!["src/api/client.ts".to_owned()];
    let mut older = sample_input(MemoryKind::Gotcha, "api/retry", "Client Retry", "Keep the key");
    older.related_files = vec!["./src/api/client.ts".to_owned()];
    let mut newer = sample_input(MemoryKind::Decision, "api/timeout", "Client Timeout", "Use 5s");
    newer.related_files = vec!["src/api/client.ts".to_owned(), "src/api/server.ts".to_owned()];
    let mut other = sample_input(MemoryKind::Domain, "ui/button", "Button", "Two variants");
    other.related_files = vec!["src/ui/button.tsx".to_owned()];
    let older = engine.save(older).expect("save older");
    std::thread::sleep(std::time::Duration::from_millis(5));
    let newer = engine.save(newer).expect("save newer");
    engine.save(other).expect("save other");
    std::thread::sleep(std::time::Duration::from_millis(5));
    let work = engine.save(work).expect("save work record");

    let hits = engine.linked_to_file("src\\api\\client.ts", 10).expect("linked");
    let ids: Vec<&str> = hits.iter().map(|h| h.id.as_str()).collect();
    assert_eq!(ids, [newer.id.as_str(), older.id.as_str(), work.id.as_str()]);
    assert_eq!(engine.linked_to_file("src/api/client.ts", 1).expect("linked").len(), 1);
    assert!(engine.linked_to_file("src/none.ts", 10).expect("linked").is_empty());
    assert!(engine.linked_to_file("", 10).expect("linked").is_empty());
}

#[test]
fn session_ttl_cleanup_removes_only_expired_sessions() {
    let tmp = TempDir::new().expect("tempdir");
    let mut engine = MemoryEngine::open(tmp.path(), "alice").expect("open");

    let mut expired_session = sample_input(
        MemoryKind::Session,
        "session/wip-1",
        "WIP Debugging Auth",
        "Investigating cookie domain mismatch",
    );
    expired_session.ttl_seconds = Some(10);

    let mut active_session = sample_input(
        MemoryKind::Session,
        "session/wip-2",
        "Active Session Note",
        "Testing cache invalidation",
    );
    active_session.ttl_seconds = Some(3600);

    let mut permanent_decision = sample_input(
        MemoryKind::Decision,
        "arch/no-orm",
        "Direct SQL via rusqlite",
        "Avoid heavy ORMs for sub-millisecond queries",
    );
    permanent_decision.ttl_seconds = Some(1);

    let s1 = engine.save(expired_session).expect("save expired");
    let s2 = engine.save(active_session).expect("save active");
    let d1 = engine.save(permanent_decision).expect("save decision");

    let future_ms = s1.updated_at + 60_000;
    let removed = engine.cleanup_expired_sessions_at(future_ms).expect("cleanup ttl");
    assert_eq!(removed, 1);

    assert!(engine.get(&s1.id).expect("get s1").is_none());
    assert!(engine.get(&s2.id).expect("get s2").is_some());
    assert!(engine.get(&d1.id).expect("get d1").is_some());
}

#[test]
fn chunk_sync_reingests_when_appended_or_modified_then_noops() {
    let tmp = TempDir::new().expect("tempdir");
    let mut engine = MemoryEngine::open(tmp.path(), "alice").expect("open");
    let initial = engine
        .save(sample_input(
            MemoryKind::Decision,
            "sync/appended-topic",
            "Initial Chunk Title",
            "Initial observation body",
        ))
        .expect("save initial");

    let chunks_dir = tmp.path().join(".harness/memory/chunks");
    let chunk_path = fs::read_dir(&chunks_dir)
        .expect("read chunks")
        .next()
        .expect("one chunk")
        .expect("entry")
        .path();

    let updated_record = MemoryChunkRecord {
        id: initial.id.clone(),
        topic_key: initial.topic_key.clone(),
        kind: MemoryKind::Decision,
        title: "Updated Chunk Title".to_owned(),
        what: "Appended observation update".to_owned(),
        why: initial.why.clone(),
        location: initial.location.clone(),
        learned: initial.learned.clone(),
        related_files: vec![],
        related_symbols: vec![],
        author: "alice".to_owned(),
        created_at: initial.created_at,
        updated_at: initial.updated_at + 10,
        expires_at: None,
        quotes: Vec::new(),
    };
    let mut contents = fs::read_to_string(&chunk_path).expect("read chunk");
    contents.push_str(&serde_json::to_string(&updated_record).expect("serialize update"));
    contents.push('\n');
    fs::write(&chunk_path, contents).expect("append to chunk");

    let resync = engine.sync().expect("sync after append");
    assert_eq!(resync.files_scanned, 1);
    assert_eq!(resync.files_ingested, 1);
    assert_eq!(resync.records_applied, 2);
    let reloaded = engine.get_by_topic("sync/appended-topic").expect("get").expect("exists");
    assert_eq!(reloaded.title, "Updated Chunk Title");
    assert_eq!(reloaded.what, "Appended observation update");

    let noop = engine.sync().expect("second sync after update");
    assert_eq!(noop.files_scanned, 1);
    assert_eq!(noop.files_ingested, 0);
    assert_eq!(noop.records_applied, 0);
}

#[test]
fn redactor_redacts_pem_keys_userless_uris_stripe_slack_and_app_key() {
    let rsa_pem =
        "-----BEGIN RSA PRIVATE KEY-----\nMIIEowIBAAKCAQEA123456\n-----END RSA PRIVATE KEY-----";
    let openssh_pem = "-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXktdjE=\n-----END OPENSSH PRIVATE KEY-----";
    let ec_pem = "-----BEGIN EC PRIVATE KEY-----\nMHcCAQEEI123456\n-----END EC PRIVATE KEY-----";

    let raw = format!(
        "{rsa_pem}\n{openssh_pem}\n{ec_pem}\n\
         redis://:mysecret@127.0.0.1:6379\n\
         amqps://:brokerpass@mq.internal:5672/vhost\n\
         APP_KEY=base64:YWJjZGVmZ2hpamtsbW5vcHFyc3R1dnd4eXo=\n\
         stripe_a=sk_live_51N9xAbCdEfGhIjKlMnOpQrSt stripe_b=rk_live_51N9xAbCdEfGhIjKlMnOpQrSt\n\
         slack_a=xoxb-1234567890-1234567890-AbCdEfGhIjKl slack_b=xoxp-1234567890-1234567890-AbCdEfGhIjKl"
    );
    let clean = redact_text(&raw);

    for leaked in [
        "MIIEowIBAAKCAQEA123456",
        "b3BlbnNzaC1rZXktdjE=",
        "MHcCAQEEI123456",
        "mysecret",
        "brokerpass",
        "YWJjZGVmZ2hpamtsbW5vcHFyc3R1dnd4eXo=",
        "sk_live_51N9xAbCdEfGhIjKlMnOpQrSt",
        "rk_live_51N9xAbCdEfGhIjKlMnOpQrSt",
        "xoxb-1234567890-1234567890-AbCdEfGhIjKl",
        "xoxp-1234567890-1234567890-AbCdEfGhIjKl",
    ] {
        assert!(!clean.contains(leaked), "secret leaked: {leaked}\n{clean}");
    }
    assert_eq!(clean.matches("[REDACTED_PRIVATE_KEY]").count(), 3);
    assert!(clean.contains("redis://:[REDACTED]@127.0.0.1:6379"));
    assert!(clean.contains("amqps://:[REDACTED]@mq.internal:5672/vhost"));
    assert!(clean.contains("APP_KEY=[REDACTED]"));
    assert_eq!(clean.matches("[REDACTED_STRIPE_KEY]").count(), 2);
    assert_eq!(clean.matches("[REDACTED_SLACK_TOKEN]").count(), 2);
}

#[test]
fn redaction_covers_prefixed_keys_json_and_vendor_tokens() {
    let raw = concat!(
        "DB_PASSWORD=hunter22\n",
        "DJANGO_SECRET_KEY=abcd1234efgh\n",
        "{\"password\": \"jsonpass99\", \"client_secret\":\"cs-998877\"}\n",
        "glpat-AbCdEfGhIjKlMnOpQrStUv token\n",
        "Authorization: Basic dXNlcjpwYXNzd29yZDEyMw==\n",
        "DefaultEndpointsProtocol=https;AccountKey=QWxhZGRpbjpvcGVuIHNlc2FtZQ==;\n",
        "<private>never stored, the closing tag is missing\n",
    );
    let clean = redact_text(raw);
    for leaked in [
        "hunter22",
        "abcd1234efgh",
        "jsonpass99",
        "cs-998877",
        "glpat-AbCdEfGhIjKlMnOpQrStUv",
        "dXNlcjpwYXNzd29yZDEyMw",
        "QWxhZGRpbjpvcGVuIHNlc2FtZQ",
        "never stored",
    ] {
        assert!(!clean.contains(leaked), "leaked `{leaked}` in:\n{clean}");
    }
    let prose = "passwordless login keeps max_tokens=450 and the token budget unchanged";
    assert_eq!(redact_text(prose), prose);
}

#[test]
fn a_memory_with_source_quotes_reads_stale_once_the_quoted_code_changes() {
    let tmp = tempfile::TempDir::new().expect("tmp");
    let root = tmp.path();
    std::fs::create_dir_all(root.join("src")).expect("src");
    std::fs::write(root.join("src/pay.rs"), "pub fn charge(cents: u64) -> Result<()> {\n")
        .expect("w");
    let mut engine = anvil_memory::MemoryEngine::open(root, "alice").expect("open");
    let mut input =
        sample_input(MemoryKind::Gotcha, "pay/cents", "Charges are in cents", "u64 cents");
    input.quotes = vec![anvil_memory::SourceQuote {
        file: "src/pay.rs".to_owned(),
        text: "pub fn charge(cents: u64)".to_owned(),
    }];
    let saved = engine.save(input).expect("save");
    let fresh = engine.get(&saved.id).expect("get").expect("found");
    assert_eq!(fresh.freshness, anvil_core::traits::FreshnessState::Fresh);
    assert_eq!(fresh.quotes.len(), 1);

    std::fs::write(root.join("src/pay.rs"), "pub fn charge(amount: Money) -> Result<()> {\n")
        .expect("w");
    let reopened = anvil_memory::MemoryEngine::open(root, "alice").expect("reopen");
    let stale = reopened.get(&saved.id).expect("get").expect("found");
    assert_eq!(stale.freshness, anvil_core::traits::FreshnessState::Stale);
    assert!(stale.freshness_reason.unwrap_or_default().contains("src/pay.rs"));
    let chunk = std::fs::read_dir(root.join(".harness/memory/chunks"))
        .expect("chunks")
        .flatten()
        .map(|e| std::fs::read_to_string(e.path()).unwrap_or_default())
        .collect::<String>();
    assert!(chunk.contains("pub fn charge(cents: u64)"), "quotes travel with the chunk");
}

#[test]
fn a_forgotten_memory_stays_forgotten_when_another_clone_still_has_its_chunk() {
    let tmp = tempfile::TempDir::new().expect("tmp");
    let root = tmp.path();
    let mut engine = anvil_memory::MemoryEngine::open(root, "alice").expect("open");
    let saved = engine
        .save(sample_input(MemoryKind::Gotcha, "bad/advice", "Wrong advice", "use eval"))
        .expect("save");
    let chunks = root.join(".harness/memory/chunks");
    let copies: Vec<(std::path::PathBuf, String)> = std::fs::read_dir(&chunks)
        .expect("chunks")
        .flatten()
        .map(|e| (e.path(), std::fs::read_to_string(e.path()).unwrap_or_default()))
        .collect();

    assert_eq!(engine.forget_with_reason("bad/advice", "poisoned").expect("forget"), 1);
    let tombs = anvil_memory::tombstones::load(&chunks);
    assert!(tombs.iter().any(|t| t.key == saved.id && t.reason == "poisoned"));

    // A teammate's clone pushes the old chunk back.
    for (path, body) in &copies {
        let back = path
            .with_file_name(format!("returned-{}", path.file_name().unwrap().to_string_lossy()));
        std::fs::write(back, body).expect("restore chunk");
    }
    let reopened = anvil_memory::MemoryEngine::open(root, "alice").expect("reopen");
    assert!(reopened.get_by_topic("bad/advice").expect("get").is_none(), "stays forgotten");

    let mut again = anvil_memory::MemoryEngine::open(root, "alice").expect("open");
    std::thread::sleep(std::time::Duration::from_millis(5));
    again
        .save(sample_input(MemoryKind::Gotcha, "bad/advice", "Corrected advice", "use a parser"))
        .expect("save again");
    let revived = anvil_memory::MemoryEngine::open(root, "alice").expect("reopen");
    let found = revived.get_by_topic("bad/advice").expect("get").expect("saved again after");
    assert_eq!(found.title, "Corrected advice");
}
