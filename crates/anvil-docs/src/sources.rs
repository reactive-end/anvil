//! `sources` derived from the code a concept documents (`x-anvil-paths`): one entry per path, linked
//! relative to the concept file so it resolves on GitHub, with the date git last changed it.

use std::path::{Component, Path};

use crate::frontmatter::Document;
use crate::git;
use crate::yaml::{self, Mapping, Yaml};

/// A `sources` entry for code the concept documents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeSource {
    pub id: String,
    /// Path of the file or directory relative to the concept file.
    pub resource: String,
    /// The glob as written in `x-anvil-paths`.
    pub title: String,
    pub last_modified: Option<String>,
}

impl CodeSource {
    fn to_value(&self) -> Yaml {
        let mut map = Mapping::new();
        yaml::set(&mut map, "id", yaml::string(&self.id));
        yaml::set(&mut map, "resource", yaml::string(&self.resource));
        yaml::set(&mut map, "title", yaml::string(&self.title));
        if let Some(date) = &self.last_modified {
            yaml::set(&mut map, "last_modified", yaml::string(date));
        }
        Yaml::Hash(map)
    }
}

/// The path segments of `glob` before its first wildcard.
pub fn static_prefix(glob: &str) -> String {
    let wild = |s: &str| s.contains(['*', '?', '[', '{']);
    glob.replace('\\', "/")
        .split('/')
        .filter(|s| !s.is_empty() && *s != ".")
        .take_while(|s| !wild(s))
        .collect::<Vec<_>>()
        .join("/")
}

/// `to` relative to the directory `from`; both under the same root.
fn relative(from: &Path, to: &Path) -> String {
    let parts = |p: &Path| -> Vec<String> {
        p.components()
            .filter(|c| !matches!(c, Component::CurDir))
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect()
    };
    let (from, to) = (parts(from), parts(to));
    let common = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut out: Vec<String> = vec!["..".to_owned(); from.len() - common];
    out.extend(to[common..].iter().cloned());
    out.join("/")
}

fn unique_id(base: &str, taken: &[String]) -> String {
    let mut id = base.to_owned();
    let mut n = 2;
    while taken.contains(&id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

/// One entry per glob whose static part exists in the repository at `root`.
pub fn code_sources(root: &Path, concept_dir: &Path, globs: &[String]) -> Vec<CodeSource> {
    let mut out: Vec<CodeSource> = Vec::new();
    for glob in globs {
        let prefix = static_prefix(glob);
        let target = root.join(&prefix);
        if prefix.is_empty() || !target.exists() {
            continue;
        }
        let mut resource = relative(concept_dir, &target);
        if target.is_dir() {
            resource.push('/');
        }
        if out.iter().any(|s| s.resource == resource) {
            continue;
        }
        let taken: Vec<String> = out.iter().map(|s| s.id.clone()).collect();
        let leaf = prefix.rsplit('/').next().unwrap_or(&prefix);
        out.push(CodeSource {
            id: unique_id(leaf, &taken),
            resource,
            title: glob.clone(),
            last_modified: git::last_commit_date(root, &prefix),
        });
    }
    out
}

fn entry_str<'a>(entry: &'a Yaml, key: &str) -> Option<&'a str> {
    yaml::get(entry.as_hash()?, key)?.as_str()
}

impl Document {
    /// Adds `derived` to `sources`: an entry with the same `resource` gets the new `last_modified`, a
    /// new one is appended, nothing is removed. Returns whether the frontmatter changed.
    pub fn merge_code_sources(&mut self, derived: &[CodeSource]) -> bool {
        let mut items = match self.field("sources") {
            Some(Yaml::Array(items)) => items.clone(),
            Some(Yaml::Hash(one)) => vec![Yaml::Hash(one.clone())],
            _ => Vec::new(),
        };
        let before = items.clone();
        for source in derived {
            let same =
                items.iter_mut().find(|e| entry_str(e, "resource") == Some(&source.resource));
            match same {
                Some(Yaml::Hash(entry)) => {
                    if let Some(date) = &source.last_modified {
                        yaml::set(entry, "last_modified", yaml::string(date));
                    }
                }
                _ => {
                    let taken: Vec<String> = items
                        .iter()
                        .filter_map(|e| entry_str(e, "id"))
                        .map(str::to_owned)
                        .collect();
                    let id = unique_id(&source.id, &taken);
                    items.push(CodeSource { id, ..source.clone() }.to_value());
                }
            }
        }
        if items == before {
            return false;
        }
        let meta = self.meta_mut();
        if yaml::get(meta, "sources").is_some() {
            yaml::set(meta, "sources", Yaml::Array(items));
        } else {
            yaml::insert_before(meta, crate::KEY_PATHS, "sources", Yaml::Array(items));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globs_reduce_to_their_static_part_and_paths_are_relative_to_the_concept() {
        assert_eq!(static_prefix("crates/core/src/issue/**"), "crates/core/src/issue");
        assert_eq!(static_prefix("./src/**/*.ts"), "src");
        assert_eq!(static_prefix("**/*.rs"), "");
        let from = Path::new("/r/.harness/docs/core/issue");
        assert_eq!(
            relative(from, Path::new("/r/crates/core/src/issue.rs")),
            "../../../../crates/core/src/issue.rs"
        );
        assert_eq!(unique_id("issue", &["issue".to_owned(), "issue-2".to_owned()]), "issue-3");
    }
}
