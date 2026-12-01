//! `index.md` listings written the way the OKF reference tooling (`okf_index.py`) writes them: one
//! `# <type>` section per concept type plus `# Subdirectories`, entries sorted by title, each with
//! the linked concept's `description`. Running that tool on a bundle Anvil wrote changes nothing.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use anvil_core::fs_util::atomic_write;
use anyhow::Result;

use crate::concept::{is_reserved, markdown_files};
use crate::frontmatter::Document;

const INDEX: &str = "index.md";
const SUBDIRS: &str = "Subdirectories";

#[derive(Debug, Clone)]
struct Entry {
    title: String,
    link: String,
    desc: String,
}

type Sections = BTreeMap<String, Vec<Entry>>;

fn read(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    Some(text.strip_prefix('\u{feff}').map(str::to_owned).unwrap_or(text))
}

/// `# Heading` (one `#`) of an index section.
fn heading_of(line: &str) -> Option<&str> {
    let rest = line.strip_prefix('#')?;
    let trimmed = rest.trim();
    (rest.starts_with(char::is_whitespace) && !trimmed.is_empty()).then_some(trimmed)
}

/// `* [title](link) - description`.
fn bullet_of(line: &str) -> Option<Entry> {
    let rest = line.strip_prefix('*')?;
    let rest = rest.strip_prefix(char::is_whitespace)?.trim_start().strip_prefix('[')?;
    let (title, rest) = rest.split_once("](")?;
    let (link, rest) = rest.split_once(')')?;
    if title.is_empty() || title.contains(']') || link.is_empty() {
        return None;
    }
    let desc = match rest.trim_start() {
        "" => "",
        tail if rest.starts_with(char::is_whitespace) => {
            tail.strip_prefix('-').filter(|t| t.starts_with(char::is_whitespace))?.trim()
        }
        _ => return None,
    };
    Some(Entry { title: title.to_owned(), link: link.to_owned(), desc: desc.to_owned() })
}

fn parse_index(path: &Path) -> Sections {
    let mut sections = Sections::new();
    let Some(text) = read(path) else {
        return sections;
    };
    let mut heading = String::new();
    for line in text.lines() {
        if let Some(found) = heading_of(line) {
            found.clone_into(&mut heading);
        } else if let Some(entry) = bullet_of(line.trim()).filter(|_| !heading.is_empty()) {
            sections.entry(heading.clone()).or_default().push(entry);
        }
    }
    sections
}

fn subdir_descriptions(sections: &Sections) -> HashMap<String, String> {
    let entries = sections.get(SUBDIRS).map(Vec::as_slice).unwrap_or_default();
    entries
        .iter()
        .map(|e| {
            let link = e.link.trim_end_matches('/');
            let name = link.strip_suffix(&format!("/{INDEX}")).unwrap_or(link).trim_matches('/');
            (if name.is_empty() { e.title.clone() } else { name.to_owned() }, e.desc.clone())
        })
        .collect()
}

/// Hand-listed bullets pointing at a non-Markdown file of `dir` that still exists.
fn carried_over(sections: &Sections, dir: &Path) -> Sections {
    let mut keep = Sections::new();
    for (heading, entries) in sections.iter().filter(|(h, _)| *h != SUBDIRS) {
        for entry in entries {
            let skip = entry.link.ends_with(".md") || entry.link.contains("://");
            if !skip && dir.join(&entry.link).exists() {
                keep.entry(heading.clone()).or_default().push(entry.clone());
            }
        }
    }
    keep
}

/// The `---` block at the top of an existing index, with a blank line after it.
fn frontmatter_block(path: &Path) -> String {
    let Some(text) = read(path) else {
        return String::new();
    };
    let lines: Vec<&str> = text.lines().collect();
    if lines.first().is_none_or(|l| l.trim() != "---") {
        return String::new();
    }
    match lines.iter().skip(1).position(|l| l.trim() == "---") {
        Some(end) => format!("{}\n\n", lines[..end + 2].join("\n")),
        None => String::new(),
    }
}

fn build_text(sections: &Sections) -> String {
    let mut out = Vec::new();
    for (heading, entries) in sections.iter().filter(|(_, e)| !e.is_empty()) {
        let mut sorted = entries.clone();
        sorted.sort_by_key(|e| e.title.to_lowercase());
        let mut lines = vec![format!("# {heading}"), String::new()];
        for e in sorted {
            let desc = if e.desc.is_empty() { String::new() } else { format!(" - {}", e.desc) };
            lines.push(format!("* [{}]({}){desc}", e.title, e.link));
        }
        out.push(lines.join("\n"));
    }
    if out.is_empty() { String::new() } else { format!("{}\n", out.join("\n\n")) }
}

/// Every directory of the bundle that holds Markdown, deepest first.
fn directories(bundle_dir: &Path) -> Vec<PathBuf> {
    let mut dirs = std::collections::BTreeSet::new();
    for file in markdown_files(bundle_dir) {
        let mut dir = file.parent().map(Path::to_path_buf);
        while let Some(current) = dir {
            let at_root = current == bundle_dir;
            dirs.insert(current.clone());
            dir = if at_root { None } else { current.parent().map(Path::to_path_buf) };
        }
    }
    let mut out: Vec<PathBuf> = dirs.into_iter().filter(|d| d.starts_with(bundle_dir)).collect();
    let depth = |d: &PathBuf| d.strip_prefix(bundle_dir).map_or(0, |r| r.components().count());
    out.sort_by(|a, b| depth(b).cmp(&depth(a)).then_with(|| a.cmp(b)));
    out
}

fn concept_entry(path: &Path, name: &str) -> Option<(String, Entry)> {
    let doc = Document::parse(&read(path)?).ok()?;
    let stem = name.strip_suffix(".md").unwrap_or(name);
    let entry = Entry {
        title: doc.title().unwrap_or(stem).to_owned(),
        link: name.to_owned(),
        desc: doc.description().unwrap_or_default().trim().to_owned(),
    };
    Some((doc.concept_type().unwrap_or("Other").to_owned(), entry))
}

/// Regenerates every `index.md` of the bundle at `bundle_dir`; returns the files it rewrote.
pub fn reindex(bundle_dir: &Path) -> Result<Vec<PathBuf>> {
    regenerate(bundle_dir, true)
}

/// The `index.md` files of the bundle that differ from what `reindex` would write.
pub fn outdated(bundle_dir: &Path) -> Vec<PathBuf> {
    regenerate(bundle_dir, false).unwrap_or_default()
}

fn regenerate(bundle_dir: &Path, write: bool) -> Result<Vec<PathBuf>> {
    let mut changed = Vec::new();
    let mut dir_desc: HashMap<PathBuf, String> = HashMap::new();
    for dir in directories(bundle_dir) {
        let index = dir.join(INDEX);
        let previous = parse_index(&index);
        let known = subdir_descriptions(&previous);
        let mut sections = Sections::new();
        let mut children: Vec<_> = fs::read_dir(&dir)?.flatten().map(|e| e.path()).collect();
        children.sort();
        for child in children {
            let name = child.file_name().map(|n| n.to_string_lossy().into_owned());
            let Some(name) = name.filter(|n| !n.starts_with('.')) else { continue };
            if child.is_file() && name.ends_with(".md") && !is_reserved(&child) {
                if let Some((heading, entry)) = concept_entry(&child, &name) {
                    sections.entry(heading).or_default().push(entry);
                }
            } else if child.is_dir() && child.join(INDEX).exists() {
                // A folder holding one concept is described by it, so the entry follows the
                // concept's `description`; other folders keep the description already written.
                let desc = dir_desc
                    .get(&child)
                    .or_else(|| known.get(&name).filter(|d| !d.is_empty()))
                    .cloned()
                    .unwrap_or_default();
                let link = format!("{name}/{INDEX}");
                sections.entry(SUBDIRS.to_owned()).or_default().push(Entry {
                    title: name,
                    link,
                    desc,
                });
            }
        }
        for (heading, entries) in carried_over(&previous, &dir) {
            sections.entry(heading).or_default().extend(entries);
        }
        let mut text = build_text(&sections);
        if text.is_empty() {
            continue;
        }
        if dir == bundle_dir {
            text = format!("{}{text}", frontmatter_block(&index));
        }
        // A CRLF checkout of the same text is current: git normalises line endings.
        let current = read(&index).map(|t| t.replace("\r\n", "\n"));
        if current.as_deref() != Some(text.as_str()) {
            if write {
                atomic_write(&index, text.as_bytes())?;
            }
            changed.push(index.clone());
        }
        if dir != bundle_dir {
            let concepts: Vec<&Entry> =
                sections.iter().filter(|(h, _)| *h != SUBDIRS).flat_map(|(_, e)| e).collect();
            if let [only] = concepts.as_slice()
                && !only.desc.is_empty()
            {
                dir_desc.insert(dir.clone(), only.desc.clone());
            }
        }
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bullets_and_headings_parse_like_the_reference_tool() {
        let e = bullet_of("* [Orders](orders/index.md) - Order placement.").expect("bullet");
        assert_eq!(
            (e.title.as_str(), e.link.as_str(), e.desc.as_str()),
            ("Orders", "orders/index.md", "Order placement.")
        );
        assert!(bullet_of("- [x](y.md) - z").is_none());
        assert_eq!(bullet_of("* [x](run.py)").map(|e| e.desc), Some(String::new()));
        assert_eq!(heading_of("# Code Module"), Some("Code Module"));
        assert_eq!(heading_of("## 2026-01-01"), None);
    }

    #[test]
    fn a_folder_entry_follows_its_only_concept_and_others_keep_their_text() {
        let tmp = tempfile::TempDir::new().expect("tmp");
        let root = tmp.path();
        let write = |rel: &str, text: &str| {
            let path = root.join(rel);
            fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
            fs::write(path, text).expect("write");
        };
        let concept =
            |d: &str| format!("---\ntype: Code Module\ntitle: Orders\ndescription: {d}\n---\n");
        write("index.md", "---\nokf_version: \"0.3\"\n---\n");
        write("orders/overview.md", &concept("Old."));
        write("lib/a/overview.md", &concept("A."));
        reindex(root).expect("reindex");
        let index = fs::read_to_string(root.join("index.md")).expect("index");
        let edited = index.replace("* [lib](lib/index.md)", "* [lib](lib/index.md) - Shared code.");
        fs::write(root.join("index.md"), edited).expect("describe lib");
        write("orders/overview.md", &concept("New."));
        reindex(root).expect("reindex again");
        assert_eq!(
            fs::read_to_string(root.join("index.md")).expect("index"),
            "---\nokf_version: \"0.3\"\n---\n\n# Subdirectories\n\n* [lib](lib/index.md) - Shared \
             code.\n* [orders](orders/index.md) - New.\n"
        );
        assert!(outdated(root).is_empty());
    }
}
