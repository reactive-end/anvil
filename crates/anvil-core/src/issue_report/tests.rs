use std::path::Path;

use super::*;

fn draft(title: &str) -> IssueDraft {
    IssueDraft {
        kind: Some(IssueKind::FalsePositive),
        component: "root-hygiene".to_owned(),
        title: title.to_owned(),
        what_happened: "index.html in C:/Work/acme-shop is flagged".to_owned(),
        expected: "Vite's root files are allowed".to_owned(),
        steps: vec!["npm create vite@latest".to_owned(), "anvil check".to_owned()],
        evidence: Some("Root-level file `index.html` is not in root_allowlist".to_owned()),
    }
}

fn sanitizer() -> Sanitizer {
    Sanitizer::for_repo(Some(Path::new("C:/Work/acme-shop")), None)
}

#[test]
fn a_report_is_sanitized_queued_once_and_counted_when_repeated() {
    let tmp = tempfile::TempDir::new().unwrap();
    let store = IssueStore::at(tmp.path());
    let first =
        store.queue(&draft("Vite root files flagged"), &sanitizer(), vec!["vite".into()]).unwrap();
    let QueueOutcome::Queued(issue) = first else { panic!("{first:?}") };
    assert!(!issue.what_happened.contains("acme-shop"), "{}", issue.what_happened);
    assert_eq!(issue.fingerprint.len(), 12);

    let again = store.queue(&draft("vite ROOT files, flagged!"), &sanitizer(), Vec::new()).unwrap();
    let QueueOutcome::AlreadyPending(waiting) = again else { panic!("{again:?}") };
    assert_eq!(waiting.occurrences, 2);
    assert_eq!(store.pending().len(), 1);
}

#[test]
fn a_filed_report_is_not_queued_again_for_the_same_version() {
    let tmp = tempfile::TempDir::new().unwrap();
    let store = IssueStore::at(tmp.path());
    let QueueOutcome::Queued(issue) =
        store.queue(&draft("Vite root files flagged"), &sanitizer(), Vec::new()).unwrap()
    else {
        panic!()
    };
    store.mark_sent(&issue, "https://github.com/o/r/issues/7").unwrap();
    assert!(store.pending().is_empty());
    assert_eq!(store.filed_last_day(), 1);
    let again = store.queue(&draft("Vite root files flagged"), &sanitizer(), Vec::new()).unwrap();
    assert!(matches!(again, QueueOutcome::AlreadyFiled(_)), "{again:?}");

    let told = store.take_unannounced();
    assert_eq!(told.len(), 1);
    assert!(store.take_unannounced().is_empty(), "each filing is announced once");
}

#[test]
fn a_report_without_title_or_description_is_refused() {
    let tmp = tempfile::TempDir::new().unwrap();
    let store = IssueStore::at(tmp.path());
    let empty = IssueDraft { title: "x".into(), ..IssueDraft::default() };
    assert!(store.queue(&empty, &sanitizer(), Vec::new()).is_err());
}

#[test]
fn the_body_carries_the_report_id_and_no_code_fence_breaks_out() {
    let mut issue =
        prepare(&draft("Vite root files flagged"), &sanitizer(), vec!["vite".into()]).unwrap();
    issue.evidence = Some("```rm -rf```".to_owned());
    let body = render_body(&issue);
    assert!(body.contains(&format!("Report id: `{}`", issue.fingerprint)));
    assert!(body.contains("1. npm create vite@latest"));
    assert_eq!(body.matches("```").count(), 2, "{body}");
    assert!(render::issue_title(&issue).starts_with("[auto] false positive in root-hygiene:"));
}
