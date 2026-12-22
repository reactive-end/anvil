//! What `anvil mem review` lists: evidence that is gone, files committed since, and repetition.

use anvil_memory::review::Commits;
use anvil_memory::{MemoryEngine, MemoryKind, ObservationInput, SourceQuote};
use tempfile::TempDir;

fn input(kind: MemoryKind, key: &str, title: &str, what: &str) -> ObservationInput {
    let mut input = ObservationInput::new(kind, title, what, "because", "here", "");
    input.topic_key = Some(key.to_owned());
    input
}

/// Commits at the given distances (ms) after `from`, the later ones touching `file`.
fn commits(from: i64, own: i64, touching: &[i64], file: &str) -> Commits {
    let times: Vec<i64> = touching.iter().map(|after| from + after).collect();
    let mut all = vec![from + own];
    all.extend(&times);
    Commits { all, by_file: std::iter::once((file.to_owned(), times)).collect() }
}

#[test]
fn a_review_lists_records_whose_files_were_committed_after_their_own_work() {
    let dir = TempDir::new().expect("tmp");
    let mut engine = MemoryEngine::open(dir.path(), "ada").expect("open");
    let mut linked = input(MemoryKind::Gotcha, "api/retry", "Retries", "Keep the key header");
    linked.related_files = vec!["src/client.ts".to_owned()];
    let saved = engine.save(linked).expect("save");
    let mut work = input(MemoryKind::Session, "session:task:T-1", "T-1 done", "Retries");
    work.related_files = vec!["src/client.ts".to_owned()];
    engine.save(work).expect("save");

    let own_only = commits(saved.updated_at, 10, &[], "src/client.ts");
    let calm = engine.review(&own_only).expect("review");
    assert!(calm.left_behind.is_empty(), "the work it is about is no change to it: {calm:?}");

    let later = commits(saved.updated_at, 10, &[20, 30], "src/client.ts");
    let review = engine.review(&later).expect("review");
    assert_eq!(review.checked, 1, "session records are left out");
    let [found] = review.left_behind.as_slice() else { panic!("{review:?}") };
    assert_eq!((found.topic_key.as_str(), found.commits), ("api/retry", 2));
}

#[test]
fn a_quote_that_holds_settles_a_record_and_one_that_broke_comes_first() {
    let dir = TempDir::new().expect("tmp");
    std::fs::create_dir_all(dir.path().join("src")).expect("dir");
    std::fs::write(dir.path().join("src/client.ts"), "const RETRIES = 3;\n").expect("write");
    let mut engine = MemoryEngine::open(dir.path(), "ada").expect("open");
    let mut last = 0;
    for (key, text) in [("api/holds", "RETRIES = 3"), ("api/broke", "RETRIES = 5"), ("api/no", "")]
    {
        let mut record = input(MemoryKind::Decision, key, key, "How often a call is retried");
        record.related_files = vec!["src/client.ts".to_owned()];
        if !text.is_empty() {
            let file = "src/client.ts".to_owned();
            record.quotes = vec![SourceQuote { file, text: text.to_owned() }];
        }
        last = engine.save(record).expect("save").updated_at;
    }
    let review = engine.review(&commits(last, 10, &[20], "src/client.ts")).expect("review");
    let keys: Vec<&str> = review.left_behind.iter().map(|r| r.topic_key.as_str()).collect();
    assert_eq!(keys, ["api/broke", "api/no"], "{review:?}");
}

#[test]
fn records_that_say_the_same_are_paired_and_unlinked_ones_are_named() {
    let dir = TempDir::new().expect("tmp");
    let mut engine = MemoryEngine::open(dir.path(), "ada").expect("open");
    let same = "Invoice totals round half away from zero in cents before taxes apply";
    engine.save(input(MemoryKind::Domain, "billing/round", "Rounding", same)).expect("save");
    engine.save(input(MemoryKind::Gotcha, "billing/cents", "Rounding cents", same)).expect("save");
    let other = "Buttons take one of two variants, primary or ghost";
    engine.save(input(MemoryKind::Domain, "ui/button", "Buttons", other)).expect("save");
    let review = engine.review(&Commits::default()).expect("review");
    let [pair] = review.repeated.as_slice() else { panic!("{review:?}") };
    assert_eq!((pair.topic_key.as_str(), pair.other.as_str()), ("billing/round", "billing/cents"));
    assert_eq!(review.unlinked.len(), 3);
}
