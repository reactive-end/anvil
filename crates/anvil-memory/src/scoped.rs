//! The user's global memory next to each repository's: where it lives and how results merge.

use std::path::PathBuf;

use crate::model::SearchHit;

/// `<home>/.anvil/memory` (`$ANVIL_HOME/memory` when set): memories about the machine and the
/// person (installed tools, preferences) that every repository should see.
pub fn global_memory_dir() -> Option<PathBuf> {
    anvil_core::user_config::anvil_dir().map(|dir| dir.join("memory"))
}

/// Merges repository and global hits into at most `limit`, keeping each list's own ranking.
/// BM25 scores of two databases do not compare, so the global list keeps a third of the slots
/// (at least one) when it has hits, and leftover slots go to whichever list has more.
pub fn merge_hits(repo: Vec<SearchHit>, global: Vec<SearchHit>, limit: usize) -> Vec<SearchHit> {
    let global_share = if global.is_empty() { 0 } else { limit.div_ceil(3).max(1) };
    let repo_take = limit.saturating_sub(global_share.min(global.len())).min(repo.len());
    let global_take = limit.saturating_sub(repo_take).min(global.len());
    let mut merged: Vec<SearchHit> = repo.into_iter().take(repo_take).collect();
    let seen: Vec<String> = merged.iter().map(|h| h.topic_key.clone()).collect();
    merged.extend(global.into_iter().filter(|h| !seen.contains(&h.topic_key)).take(global_take));
    merged
}

#[cfg(test)]
mod tests {
    use anvil_core::traits::FreshnessState;

    use super::*;
    use crate::model::{MemoryKind, MemoryScope};

    fn hit(key: &str, scope: MemoryScope) -> SearchHit {
        SearchHit {
            id: key.to_owned(),
            topic_key: key.to_owned(),
            kind: MemoryKind::Domain,
            title: key.to_owned(),
            updated_at: 0,
            freshness: FreshnessState::Fresh,
            snippet: String::new(),
            scope,
        }
    }

    fn keys(hits: &[SearchHit]) -> Vec<&str> {
        hits.iter().map(|h| h.topic_key.as_str()).collect()
    }

    #[test]
    fn global_hits_keep_a_third_of_the_slots_when_the_repo_fills_the_rest() {
        let repo: Vec<_> = (0..10).map(|i| hit(&format!("r{i}"), MemoryScope::Repo)).collect();
        let global: Vec<_> = (0..10).map(|i| hit(&format!("g{i}"), MemoryScope::Global)).collect();
        let merged = merge_hits(repo, global, 6);
        assert_eq!(keys(&merged), ["r0", "r1", "r2", "r3", "g0", "g1"]);
    }

    #[test]
    fn a_short_list_leaves_its_slots_to_the_other() {
        let repo = vec![hit("r0", MemoryScope::Repo)];
        let global: Vec<_> = (0..5).map(|i| hit(&format!("g{i}"), MemoryScope::Global)).collect();
        assert_eq!(keys(&merge_hits(repo, global, 4)), ["r0", "g0", "g1", "g2"]);
        let repo: Vec<_> = (0..5).map(|i| hit(&format!("r{i}"), MemoryScope::Repo)).collect();
        assert_eq!(keys(&merge_hits(repo, Vec::new(), 3)), ["r0", "r1", "r2"]);
    }
}
