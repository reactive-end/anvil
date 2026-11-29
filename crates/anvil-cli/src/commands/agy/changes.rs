//! What a run changed in the working tree: the files Git reports as changed or untracked, with a
//! hash of their content, compared before and after.

use std::collections::BTreeMap;
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::Path;

use anvil_core::git::{self, DiffScope};

/// Changed or untracked files and a content hash (`None` when the file is gone).
pub type Snapshot = BTreeMap<String, Option<u64>>;

/// The working tree's changed and untracked files right now.
pub fn snapshot(root: &Path) -> Snapshot {
    git::changed_files(root, DiffScope::WorkingTree)
        .unwrap_or_default()
        .into_iter()
        .map(|rel| {
            let hash = fs::read(root.join(&rel)).ok().map(|bytes| {
                let mut hasher = DefaultHasher::new();
                bytes.hash(&mut hasher);
                hasher.finish()
            });
            (rel, hash)
        })
        .collect()
}

/// Files whose content differs between the two snapshots: new changes, further edits to files that
/// were already changed, and files brought back to their committed state.
pub fn changed_between(before: &Snapshot, after: &Snapshot) -> Vec<String> {
    let edited = after.iter().filter(|(path, hash)| before.get(*path) != Some(hash));
    let restored = before.keys().filter(|path| !after.contains_key(*path));
    let mut paths: Vec<String> =
        edited.map(|(path, _)| path.clone()).chain(restored.cloned()).collect();
    paths.sort();
    paths.dedup();
    paths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_files_whose_content_moved_count() {
        let before: Snapshot = [
            ("a.rs".to_owned(), Some(1)),
            ("b.rs".to_owned(), Some(2)),
            ("c.rs".to_owned(), Some(3)),
        ]
        .into();
        let after: Snapshot =
            [("a.rs".to_owned(), Some(1)), ("b.rs".to_owned(), Some(9)), ("d.rs".to_owned(), None)]
                .into();
        assert_eq!(changed_between(&before, &after), ["b.rs", "c.rs", "d.rs"]);
        assert!(changed_between(&before, &before).is_empty());
    }
}
