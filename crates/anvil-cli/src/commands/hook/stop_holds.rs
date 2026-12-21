//! How often the code gates have held the current turn. A hold sends the agent back to fix what
//! was found, and its next `Stop` is judged again; after [`MAX_HOLDS`] the turn ends and a person
//! hears what is left, so a finding the agent cannot fix never loops.

use std::path::Path;

use anvil_core::fs_util::atomic_write;
use anvil_hooks::session_scope::session_file;
use serde::{Deserialize, Serialize};

/// Times the code gates may hold one turn, the first one included.
const MAX_HOLDS: u32 = 3;

#[derive(Debug, Default, Serialize, Deserialize)]
struct Holds {
    count: u32,
}

/// Forgets the holds of the turn before; called when the user's next one begins.
pub fn reset(root: &Path, session: Option<&str>) {
    let _ = std::fs::remove_file(session_file(root, session, "holds"));
}

/// Counts one more hold in the repository at `dir`, or returns `false` when it has had enough.
/// Without a record there would be no end to it, so a failed write also ends the holding.
pub fn take(dir: &Path, session: Option<&str>) -> bool {
    let path = session_file(dir, session, "holds");
    let held: Holds = std::fs::read(&path)
        .ok()
        .and_then(|raw| serde_json::from_slice(&raw).ok())
        .unwrap_or_default();
    let next = Holds { count: held.count + 1 };
    next.count <= MAX_HOLDS
        && serde_json::to_vec(&next).is_ok_and(|json| atomic_write(&path, &json).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_is_held_a_few_times_and_the_next_one_starts_over() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::create_dir_all(dir.path().join(".harness/.state/sessions")).expect("state");
        let held = |n: u32| (0..n).map(|_| take(dir.path(), Some("s1"))).collect::<Vec<_>>();
        assert_eq!(held(4), [true, true, true, false]);
        assert!(take(dir.path(), Some("s2")), "another session has its own count");
        reset(dir.path(), Some("s1"));
        assert_eq!(held(1), [true]);
    }
}
