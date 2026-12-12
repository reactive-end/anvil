//! Pins: constraints the person set for this repository ("do not touch the billing module", "no
//! commits today") that every new or compacted session hears again. A conversation forgets what
//! was said before a compaction; a pin is put back into it.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::fs_util::atomic_write;

/// Pins kept at most; the oldest go first.
pub const MAX_PINS: usize = 20;

/// One pinned constraint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pin {
    pub text: String,
    pub created_at: DateTime<Utc>,
}

fn path(root: &Path) -> PathBuf {
    root.join(".harness").join(".state").join("pins.json")
}

/// The repository's pins, oldest first.
pub fn list(root: &Path) -> Vec<Pin> {
    std::fs::read_to_string(path(root))
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn save(root: &Path, pins: &[Pin]) -> Result<()> {
    let json = serde_json::to_string_pretty(pins)?;
    let target = path(root);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    atomic_write(&target, format!("{json}\n").as_bytes())
}

/// Adds a pin; returns its 1-based number.
pub fn add(root: &Path, text: &str) -> Result<usize> {
    let text = text.trim();
    if text.is_empty() {
        bail!("a pin needs text");
    }
    let mut pins = list(root);
    if let Some(at) = pins.iter().position(|p| p.text == text) {
        return Ok(at + 1);
    }
    pins.push(Pin { text: text.to_owned(), created_at: Utc::now() });
    if pins.len() > MAX_PINS {
        let excess = pins.len() - MAX_PINS;
        pins.drain(..excess);
    }
    save(root, &pins)?;
    Ok(pins.len())
}

/// Removes pin number `n` (1-based), or every pin for `None`; returns how many went.
pub fn remove(root: &Path, n: Option<usize>) -> Result<usize> {
    let mut pins = list(root);
    let removed = match n {
        None => std::mem::take(&mut pins).len(),
        Some(n) if n >= 1 && n <= pins.len() => {
            pins.remove(n - 1);
            1
        }
        Some(n) => bail!("there is no pin {n} (see `anvil pin list`)"),
    };
    save(root, &pins)?;
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pins_are_added_once_listed_in_order_and_removed() {
        let dir = tempfile::tempdir().expect("tmp");
        assert_eq!(add(dir.path(), "no commits today").expect("add"), 1);
        assert_eq!(add(dir.path(), "reply in Spanish").expect("add"), 2);
        assert_eq!(add(dir.path(), "no commits today").expect("same"), 1, "no duplicate");
        assert!(add(dir.path(), "  ").is_err());
        let texts: Vec<String> = list(dir.path()).into_iter().map(|p| p.text).collect();
        assert_eq!(texts, ["no commits today", "reply in Spanish"]);
        assert_eq!(remove(dir.path(), Some(1)).expect("remove"), 1);
        assert!(remove(dir.path(), Some(5)).is_err());
        assert_eq!(remove(dir.path(), None).expect("clear"), 1);
        assert!(list(dir.path()).is_empty());
    }
}
