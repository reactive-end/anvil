//! The global memory read from one repository leaves out what belongs to another project, and a
//! save that names repository files or another project's folder is kept out of it.

use std::path::{Path, PathBuf};

use anvil_core::config::AnvilConfig;
use anvil_core::isolation::Isolation;
use anvil_memory::{MemoryEngine, MemoryKind, ObservationInput, project_bound_reason};

fn input(title: &str, what: &str, files: &[&str]) -> ObservationInput {
    ObservationInput {
        topic_key: Some(format!("test:{}", title.replace(' ', "-"))),
        kind: MemoryKind::Gotcha,
        title: title.to_owned(),
        what: what.to_owned(),
        why: "why".to_owned(),
        location: "where".to_owned(),
        learned: "learned".to_owned(),
        related_files: files.iter().map(|f| (*f).to_owned()).collect(),
        related_symbols: Vec::new(),
        ttl_seconds: None,
        quotes: Vec::new(),
    }
}

/// A folder of another project, written the way the platform writes absolute paths.
fn other_project() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(r"C:\work\billing\src\auth.ts")
    } else {
        PathBuf::from("/home/someone/work/billing/src/auth.ts")
    }
}

fn view(root: &Path) -> Isolation {
    Isolation::with_machine(root, &AnvilConfig::default(), None, &[])
}

#[test]
fn project_bound_memories_stay_out_of_another_repository() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("shop");
    let mut engine =
        MemoryEngine::with_paths(&dir.path().join("global.db"), &dir.path().join("chunks"), "t")
            .unwrap();
    engine
        .save(input("gradle loopback", "Gradle needs the loopback adapter on this machine", &[]))
        .unwrap();
    engine
        .save(input("login flow", "The login validates the JWT twice", &["src/auth.ts"]))
        .unwrap();
    let foreign = format!("The login lives in {}", other_project().display());
    engine.save(input("login location", &foreign, &[])).unwrap();

    let all: Vec<String> =
        engine.search("login gradle", None, 10).unwrap().into_iter().map(|h| h.title).collect();
    assert_eq!(all.len(), 3, "{all:?}");

    engine.restrict_to(view(&root));
    let seen: Vec<String> =
        engine.search("login gradle", None, 10).unwrap().into_iter().map(|h| h.title).collect();
    assert_eq!(seen, ["gradle loopback"]);
    let context: Vec<String> =
        engine.session_context(2000).unwrap().into_iter().map(|h| h.title).collect();
    assert_eq!(context, ["gradle loopback"]);
}

#[test]
fn a_global_save_is_refused_for_repository_facts() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("shop");
    let v = view(&root);
    assert!(project_bound_reason(&["src/auth.ts".to_owned()], false, &["x"], &v).is_some());
    assert!(project_bound_reason(&[], true, &["x"], &v).is_some());
    let foreign = format!("The login lives in {}", other_project().display());
    let reason = project_bound_reason(&[], false, &[&foreign], &v).expect("names another project");
    assert!(reason.contains("another project"), "{reason}");
    assert!(
        project_bound_reason(&[], false, &["Use JDK 21 for Gradle on this machine"], &v).is_none()
    );
}
