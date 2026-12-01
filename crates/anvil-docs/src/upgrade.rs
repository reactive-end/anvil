//! Bringing a bundle an earlier Anvil wrote to the format of the OKF reference tooling: the root
//! `index.md` keeps only `okf_version`, `log.md` entries get their bold kind, concept bodies use
//! top-level sections, the code paths become `sources`, and every `index.md` is regenerated.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use anvil_core::fs_util::atomic_write;
use anyhow::Result;

use crate::bundle::Bundle;
use crate::concept;
use crate::frontmatter::Document;
use crate::markdown_edit::{LOG_HEADING, LogKind, log_bullet};
use crate::{index, sources};

const LEGACY_LOG_HEAD: &str = "# Log\n\nChange history of this bundle, newest first.\n";

/// Upgrades `bundle`; returns the files it rewrote.
pub fn upgrade_bundle(root: &Path, bundle: &Bundle) -> Result<Vec<PathBuf>> {
    let mut changed = Vec::new();
    let mut save = |path: &Path, before: &str, after: String| -> Result<()> {
        if after != before {
            atomic_write(path, after.as_bytes())?;
            changed.push(path.to_path_buf());
        }
        Ok(())
    };
    let index_path = bundle.index_path();
    if let Ok(text) = fs::read_to_string(&index_path)
        && let Some(upgraded) = root_index(&text, &bundle.project)
    {
        save(&index_path, &text, upgraded)?;
    }
    if let Ok(text) = fs::read_to_string(bundle.log_path()) {
        save(&bundle.log_path(), &text, log(&text))?;
    }
    for concept in concept::scan(root, bundle, true).concepts {
        let before = fs::read_to_string(&concept.path)?;
        let mut doc = concept.doc.clone();
        if let Some(body) = body(doc.body()) {
            doc.set_body(body);
        }
        let dir = concept.path.parent().unwrap_or(&bundle.dir);
        doc.merge_code_sources(&sources::code_sources(root, dir, &doc.code_paths()));
        save(&concept.path, &before, doc.render())?;
    }
    for path in index::reindex(&bundle.dir)? {
        if !changed.contains(&path) {
            changed.push(path);
        }
    }
    Ok(changed)
}

/// The root index without the `title` and `description` an earlier Anvil wrote by default.
fn root_index(text: &str, project: &str) -> Option<String> {
    let mut doc = Document::parse(text).ok()?;
    let title = format!("{project} documentation");
    let description =
        format!("Living documentation of {project}, kept in sync with the code by Anvil.");
    if doc.title() != Some(title.as_str()) || doc.description() != Some(description.as_str()) {
        return None;
    }
    doc.remove_field("title");
    doc.remove_field("description");
    Some(doc.render())
}

fn legacy_entry(line: &str) -> Option<String> {
    let entry = line.strip_prefix("- ")?;
    let kind = if entry.starts_with("Created [") {
        LogKind::Creation
    } else if entry.starts_with("Refreshed [") {
        LogKind::Update
    } else if entry.starts_with("Verified [") {
        LogKind::Verification
    } else if entry == "Initialised the bundle." {
        LogKind::Initialization
    } else {
        return None;
    };
    Some(log_bullet(kind, entry))
}

/// The log with Anvil's entries in `* **<kind>**: ...` form, each listed once per day.
fn log(text: &str) -> String {
    let text = text.replace("\r\n", "\n");
    let text = text
        .strip_prefix(LEGACY_LOG_HEAD)
        .map_or_else(|| text.to_owned(), |rest| format!("{LOG_HEADING}\n{rest}"));
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for line in text.lines() {
        if line.starts_with("## ") {
            seen.clear();
        }
        let line = legacy_entry(line).unwrap_or_else(|| line.to_owned());
        if line.starts_with("* ") && !seen.insert(line.clone()) {
            continue;
        }
        out.push(line);
    }
    format!("{}\n", out.join("\n").trim_end())
}

/// A body in the shape an earlier Anvil wrote (`# <title>`, then `## Purpose` and the other
/// sections) with the title line dropped and every heading one level up; `None` for any other shape.
fn body(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let first = lines.iter().position(|l| !l.trim().is_empty())?;
    lines[first].strip_prefix("# ")?;
    if !lines[first + 1..].iter().any(|l| l.trim_end() == "## Purpose") {
        return None;
    }
    let mut fenced = false;
    let mut promoted = false;
    let mut out = Vec::new();
    for &line in &lines[first + 1..] {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fenced = !fenced;
        }
        let level = line.chars().take_while(|c| *c == '#').count();
        if !fenced && level > 0 && line[level..].starts_with(' ') {
            if level == 1 {
                return None;
            }
            out.push(&line[1..]);
            promoted = true;
        } else {
            out.push(line);
        }
    }
    promoted.then(|| format!("\n{}\n", out.join("\n").trim_matches('\n')))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_bodies_lose_the_title_and_move_their_sections_up() {
        let legacy =
            "# orders\n\n## Purpose\n\nText.\n\n### Detail\n\n```sh\n## not a heading\n```\n";
        let upgraded = body(legacy).expect("legacy shape");
        assert_eq!(upgraded, "\n# Purpose\n\nText.\n\n## Detail\n\n```sh\n## not a heading\n```\n");
        assert!(body(&upgraded).is_none(), "an upgraded body is left alone");
        assert!(body("# A\n\n# B\n").is_none());
    }

    #[test]
    fn legacy_log_entries_get_their_kind_once_per_day() {
        let legacy = format!(
            "{LEGACY_LOG_HEAD}\n## 2026-11-30\n\n- Refreshed [a](a/overview.md).\n- Refreshed [a](a/overview.md).\n- Created [b](b/overview.md).\n\n## 2026-11-29\n\n- Initialised the bundle.\n- Refreshed [a](a/overview.md).\n"
        );
        let crlf = legacy.replace('\n', "\r\n");
        assert_eq!(log(&crlf), log(&legacy), "a CRLF checkout upgrades alike");
        assert_eq!(
            log(&legacy),
            "# Bundle history\n\n## 2026-11-30\n\n* **Update**: Refreshed [a](a/overview.md).\n* **Creation**: Created [b](b/overview.md).\n\n## 2026-11-29\n\n* **Initialization**: Initialised the bundle.\n* **Update**: Refreshed [a](a/overview.md).\n"
        );
    }
}
