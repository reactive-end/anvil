//! Where an absolute Python import lives when the code is not imported from the repository root.
//!
//! Projects often hold several Python sources side by side (`code/voz/`, `code/llm/`), each run
//! with its own folder on `PYTHONPATH`, so `from voz.turno import X` names `code/voz-local/voz/
//! turno.py`. Every Python file is indexed under each of its path suffixes; an import picks the
//! file whose source root contains the importer, else the one closest to it.

use rustc_hash::FxHashMap;

use crate::model::CodeGraph;

/// Module path (`voz/turno`, `voz` for `voz/__init__.py`) to the files that define it.
#[derive(Debug, Clone, Default)]
pub struct PythonModules {
    by_suffix: FxHashMap<String, Vec<String>>,
}

impl PythonModules {
    /// Indexes every Python file of `graph`.
    pub fn from_graph(graph: &CodeGraph) -> Self {
        let mut by_suffix: FxHashMap<String, Vec<String>> = FxHashMap::default();
        for file in graph.file_hashes.keys() {
            let Some(stem) = module_stem(file) else {
                continue;
            };
            let segments: Vec<&str> = stem.split('/').collect();
            for start in 0..segments.len() {
                by_suffix.entry(segments[start..].join("/")).or_default().push(file.clone());
            }
        }
        for files in by_suffix.values_mut() {
            files.sort();
        }
        Self { by_suffix }
    }

    /// The file `mod_rel` (`voz/turno`) names when imported from `source_file`.
    pub fn resolve(&self, source_file: &str, mod_rel: &str) -> Option<String> {
        let candidates = self.by_suffix.get(mod_rel)?;
        let source_dir = source_file.rsplit_once('/').map_or("", |(dir, _)| dir);
        let single_segment = !mod_rel.contains('/');
        let mut best: Option<(&String, bool, usize)> = None;
        for file in candidates {
            if file == source_file {
                continue;
            }
            let root = source_root(file, mod_rel);
            let contains_importer = root.is_empty()
                || source_dir == root
                || source_dir.starts_with(&format!("{root}/"));
            // A bare `import utils` only means a sibling source tree's `utils` when nothing else
            // could: standard library names would otherwise match any local file of that name.
            if single_segment && !contains_importer {
                continue;
            }
            let shared = common_prefix_len(source_dir, &root);
            let better = match best {
                None => true,
                Some((_, best_contains, best_shared)) => {
                    (contains_importer, shared) > (best_contains, best_shared)
                }
            };
            if better {
                best = Some((file, contains_importer, shared));
            }
        }
        best.map(|(file, _, _)| file.clone())
    }
}

/// `code/voz/turno` for `code/voz/turno.py`, `code/voz` for `code/voz/__init__.py`.
fn module_stem(file: &str) -> Option<&str> {
    let stem = file.strip_suffix(".py").or_else(|| file.strip_suffix(".pyi"))?;
    Some(stem.strip_suffix("/__init__").unwrap_or(stem))
}

/// The folder that must be on `PYTHONPATH` for `file` to be imported as `mod_rel`.
fn source_root(file: &str, mod_rel: &str) -> String {
    let stem = module_stem(file).unwrap_or(file);
    stem.strip_suffix(mod_rel).unwrap_or("").trim_end_matches('/').to_owned()
}

/// Number of leading path segments `a` and `b` share.
fn common_prefix_len(a: &str, b: &str) -> usize {
    a.split('/').zip(b.split('/')).take_while(|(x, y)| x == y && !x.is_empty()).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn modules(files: &[&str]) -> PythonModules {
        let mut graph = CodeGraph::new("repo");
        for file in files {
            graph.file_hashes.insert((*file).to_owned(), "h".to_owned());
        }
        PythonModules::from_graph(&graph)
    }

    #[test]
    fn an_import_finds_the_package_of_its_own_source_tree_first() {
        let index = modules(&[
            "code/voz-local/voz/turno.py",
            "code/voz-local/pruebas/test_turno.py",
            "code/otra/voz/turno.py",
        ]);
        assert_eq!(
            index.resolve("code/voz-local/pruebas/test_turno.py", "voz/turno").as_deref(),
            Some("code/voz-local/voz/turno.py")
        );
    }

    #[test]
    fn a_dotted_import_reaches_a_sibling_source_tree() {
        let index = modules(&["code/llm-local/llm_local/llm.py", "code/orq/core/orchestrator.py"]);
        assert_eq!(
            index.resolve("code/orq/core/orchestrator.py", "llm_local/llm").as_deref(),
            Some("code/llm-local/llm_local/llm.py")
        );
    }

    #[test]
    fn packages_resolve_to_their_init_file() {
        let index = modules(&["src/app/voz/__init__.py", "src/app/main.py"]);
        assert_eq!(
            index.resolve("src/app/main.py", "voz").as_deref(),
            Some("src/app/voz/__init__.py")
        );
    }

    #[test]
    fn a_bare_name_never_jumps_to_another_source_tree() {
        let index = modules(&["tools/logging.py", "app/main.py"]);
        assert_eq!(index.resolve("app/main.py", "logging"), None);
        assert_eq!(index.resolve("tools/run.py", "logging").as_deref(), Some("tools/logging.py"));
    }
}
