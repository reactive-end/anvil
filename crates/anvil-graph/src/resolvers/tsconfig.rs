//! TypeScript/JavaScript resolution (`tsconfig.json` `baseUrl`, `paths`, relative & `index` probing).

use std::fs;
use std::path::{Path, PathBuf};

use anvil_core::fs_util::strip_jsonc;
use anvil_core::traits::{EdgeKind, EdgeRef, Language};
use rustc_hash::FxHashSet;
use serde::Deserialize;

use crate::model::{CodeGraph, NodeId};
use crate::resolvers::{
    join_normalized, normalize_join_rel, pick_preferred_symbol, pick_symbol_with_suffix,
};

const TS_EXTENSIONS: &[&str] = &[
    "",
    ".ts",
    ".tsx",
    ".mts",
    ".cts",
    ".js",
    ".jsx",
    ".mjs",
    ".cjs",
    ".json",
    "/index.ts",
    "/index.tsx",
    "/index.js",
    "/index.jsx",
    "/index.mts",
    "/index.cts",
    ".d.ts",
    "/index.d.ts",
];
/// ESM imports name the emitted file (`./x.js`) while the source is TypeScript (`x.ts`).
const EMITTED_TO_SOURCE: &[(&str, &[&str])] = &[
    (".js", &[".ts", ".tsx", ".d.ts"]),
    (".jsx", &[".tsx"]),
    (".mjs", &[".mts"]),
    (".cjs", &[".cts"]),
];

/// Parsed `tsconfig*.json` resolution configuration.
#[derive(Debug, Clone, Default)]
pub struct TsConfigRules {
    pub base_url: Option<String>,
    pub paths: Vec<(String, Vec<String>)>,
    /// Directory of the config that declared each `paths` pattern: without a `baseUrl`,
    /// TypeScript resolves the pattern's targets from there.
    paths_dirs: Vec<(String, String)>,
}

/// The configs a directory can hold, merged in this order (later files override earlier ones).
const SCOPE_CONFIG_NAMES: [&str; 3] = ["tsconfig.base.json", "tsconfig.json", "tsconfig.app.json"];

/// `tsconfig` rules per directory: a file follows the closest directory above it that has a
/// `tsconfig.json` or `tsconfig.app.json` (each app of a monorepo), else the repository root.
#[derive(Debug, Clone, Default)]
pub struct TsConfigScopes {
    /// Repository-relative directory and its rules, deepest directory first; the root is `""`.
    scopes: Vec<(String, TsConfigRules)>,
}

impl TsConfigScopes {
    /// Loads the root rules plus every config directory above the TypeScript/JavaScript files in
    /// `files` (repository-relative), so a single-file update only probes that file's ancestors.
    pub fn load<'a>(repo_root: &Path, files: impl IntoIterator<Item = &'a str>) -> Self {
        let mut checked: FxHashSet<String> = FxHashSet::default();
        let mut scopes = Vec::new();
        for file in files.into_iter().filter(|f| is_ts_family(f)) {
            let mut dir = file.rsplit_once('/').map_or("", |(d, _)| d);
            while !dir.is_empty() && checked.insert(dir.to_owned()) {
                let abs = repo_root.join(dir);
                if ["tsconfig.json", "tsconfig.app.json"].iter().any(|n| abs.join(n).is_file()) {
                    scopes.push((dir.to_owned(), TsConfigRules::load_dir(repo_root, &abs)));
                }
                dir = dir.rsplit_once('/').map_or("", |(d, _)| d);
            }
        }
        scopes.sort_by_key(|(dir, _)| std::cmp::Reverse(dir.len()));
        scopes.push((String::new(), TsConfigRules::load(repo_root)));
        Self { scopes }
    }

    /// The rules `source_file` resolves its imports with.
    pub fn rules_for(&self, source_file: &str) -> &TsConfigRules {
        static EMPTY: TsConfigRules =
            TsConfigRules { base_url: None, paths: Vec::new(), paths_dirs: Vec::new() };
        self.scopes
            .iter()
            .find(|(dir, _)| {
                dir.is_empty()
                    || source_file.strip_prefix(dir.as_str()).is_some_and(|r| r.starts_with('/'))
            })
            .map_or(&EMPTY, |(_, rules)| rules)
    }
}

fn is_ts_family(file: &str) -> bool {
    matches!(
        anvil_ast::detect_language(Path::new(file)),
        Language::TypeScript | Language::Tsx | Language::JavaScript | Language::Jsx
    )
}

/// `extends` is a path, or since TypeScript 5.0 a list of paths applied in order.
#[derive(Deserialize)]
#[serde(untagged)]
enum RawExtends {
    One(String),
    Many(Vec<String>),
}

impl RawExtends {
    fn paths(&self) -> Vec<&str> {
        match self {
            Self::One(path) => vec![path.as_str()],
            Self::Many(paths) => paths.iter().map(String::as_str).collect(),
        }
    }
}

#[derive(Deserialize)]
struct RawTsConfig {
    extends: Option<RawExtends>,
    #[serde(rename = "compilerOptions")]
    compiler_options: Option<RawCompilerOptions>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCompilerOptions {
    base_url: Option<String>,
    paths: Option<std::collections::HashMap<String, Vec<String>>>,
}

impl TsConfigRules {
    /// Loads the repository root's `tsconfig.base.json` -> `tsconfig.json` -> `tsconfig.app.json`
    /// (child overrides base).
    pub fn load(repo_root: &Path) -> Self {
        Self::load_dir(repo_root, repo_root)
    }

    /// Loads one directory's configs, in [`SCOPE_CONFIG_NAMES`] order.
    fn load_dir(repo_root: &Path, dir: &Path) -> Self {
        let mut combined = Self::default();
        for name in SCOPE_CONFIG_NAMES {
            let candidate = dir.join(name);
            if candidate.is_file() {
                let mut visited = FxHashSet::default();
                combined.inherit(Self::load_file(repo_root, &candidate, &mut visited, 0));
            }
        }
        if combined.base_url.is_none() {
            combined.anchor_paths_to_their_configs();
        }
        combined.paths.sort_by_key(|a| std::cmp::Reverse(a.0.len()));
        combined
    }

    /// Takes `other`'s `baseUrl` and `paths` over the ones already set.
    fn inherit(&mut self, other: Self) {
        if other.base_url.is_some() {
            self.base_url = other.base_url;
        }
        for (pat, targets) in other.paths {
            upsert_path(&mut self.paths, pat, targets);
        }
        for (pat, dir) in other.paths_dirs {
            upsert_path(&mut self.paths_dirs, pat, dir);
        }
    }

    /// Without a `baseUrl`, each `paths` target is relative to the config that declared it.
    fn anchor_paths_to_their_configs(&mut self) {
        for (pat, targets) in &mut self.paths {
            let dir = self.paths_dirs.iter().find(|(p, _)| p == pat).map_or("", |(_, d)| d);
            for target in targets.iter_mut() {
                *target = normalize_join_rel(dir, target);
            }
        }
    }

    fn load_file(
        repo_root: &Path,
        path: &Path,
        visited: &mut FxHashSet<String>,
        depth: usize,
    ) -> Self {
        if depth > 5 {
            return Self::default();
        }
        let key = path.to_string_lossy().into_owned();
        if !visited.insert(key) {
            return Self::default();
        }
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        let cleaned = strip_jsonc(&raw);
        let Ok(parsed) = serde_json::from_str::<RawTsConfig>(&cleaned) else {
            return Self::default();
        };

        let mut rules = Self::default();
        let parents = parsed.extends.as_ref().map(RawExtends::paths).unwrap_or_default();
        for ext in parents {
            let Some(parent_dir) = path.parent() else { break };
            let Some(ep) = resolve_extends_path(repo_root, parent_dir, ext) else { continue };
            rules.inherit(Self::load_file(repo_root, &ep, visited, depth + 1));
        }

        if let Some(opts) = parsed.compiler_options {
            let config_dir = path
                .parent()
                .and_then(|p| p.strip_prefix(repo_root).ok())
                .map(|p| CodeGraph::normalize_rel_path(&p.to_string_lossy()))
                .unwrap_or_default();
            if let Some(base) = opts.base_url {
                rules.base_url = Some(normalize_join_rel(&config_dir, &base));
            }
            if let Some(paths) = opts.paths {
                for (pat, targets) in paths {
                    upsert_path(&mut rules.paths_dirs, pat.clone(), config_dir.clone());
                    upsert_path(&mut rules.paths, pat, targets);
                }
            }
        }
        rules
    }
}

fn upsert_path<T>(paths: &mut Vec<(String, T)>, pat: String, targets: T) {
    if let Some(existing) = paths.iter_mut().find(|(p, _)| p == &pat) {
        existing.1 = targets;
    } else {
        paths.push((pat, targets));
    }
}

fn resolve_extends_path(repo_root: &Path, dir: &Path, ext: &str) -> Option<PathBuf> {
    if ext.starts_with('.') || ext.starts_with('/') {
        return probe_tsconfig_candidate(&dir.join(ext));
    }
    if let Some(local) = probe_tsconfig_candidate(&dir.join(ext)) {
        return Some(local);
    }
    let mut cur = Some(dir);
    while let Some(c) = cur {
        let nm_candidate = c.join("node_modules").join(ext);
        if let Some(found) = probe_tsconfig_candidate(&nm_candidate) {
            return Some(found);
        }
        if c == repo_root {
            break;
        }
        cur = c.parent().filter(|p| p.starts_with(repo_root));
    }
    None
}

fn probe_tsconfig_candidate(base: &Path) -> Option<PathBuf> {
    if base.is_file() {
        return Some(base.to_path_buf());
    }
    let mut json_os = base.as_os_str().to_os_string();
    json_os.push(".json");
    let with_json = PathBuf::from(json_os);
    if with_json.is_file() {
        return Some(with_json);
    }
    let nested = base.join("tsconfig.json");
    nested.is_file().then_some(nested)
}

/// Resolves a TypeScript/JavaScript `EdgeRef` to a target `NodeId` when internal.
pub fn resolve_ts_edge(
    edge: &EdgeRef,
    file_imports: &[String],
    graph: &CodeGraph,
    rules: &TsConfigRules,
) -> Option<NodeId> {
    match edge.kind {
        EdgeKind::Imports | EdgeKind::ReExports => {
            resolve_module_specifier(&edge.source_file, &edge.target_path_or_symbol, graph, rules)
                .and_then(|rel| graph.node_by_id(&CodeGraph::file_node_id(&rel)).map(|(id, _)| id))
        }
        EdgeKind::UsesProp => {
            let component = edge.target_path_or_symbol.split('.').next().unwrap_or("");
            pick_preferred_symbol(component, &edge.source_file, file_imports, graph)
        }
        EdgeKind::Calls => {
            resolve_ts_call(&edge.target_path_or_symbol, &edge.source_file, file_imports, graph)
        }
        EdgeKind::Extends | EdgeKind::Implements => {
            let sym = edge
                .target_path_or_symbol
                .split('<')
                .next()
                .unwrap_or(&edge.target_path_or_symbol)
                .trim();
            pick_preferred_symbol(sym, &edge.source_file, file_imports, graph)
        }
        _ => None,
    }
}

fn resolve_ts_call(
    target: &str,
    source_file: &str,
    file_imports: &[String],
    graph: &CodeGraph,
) -> Option<NodeId> {
    let clean = target.split('<').next().unwrap_or(target).trim();
    if let Some((owner, member)) = clean.split_once('.') {
        if !owner.starts_with(|c: char| c.is_ascii_uppercase()) || member.contains('.') {
            return None;
        }
        return resolve_ts_member(owner, member, source_file, file_imports, graph, 0);
    }
    let suffix = format!("::{clean}");
    pick_symbol_with_suffix(clean, &suffix, source_file, file_imports, graph)
}

fn resolve_ts_member(
    owner: &str,
    member: &str,
    source_file: &str,
    file_imports: &[String],
    graph: &CodeGraph,
    depth: usize,
) -> Option<NodeId> {
    let suffix = format!("::{owner}.{member}");
    if let Some(hit) = pick_symbol_with_suffix(member, &suffix, source_file, file_imports, graph) {
        return Some(hit);
    }
    if depth >= 2 {
        return None;
    }
    let owner_nid = pick_preferred_symbol(owner, source_file, file_imports, graph)?;
    for edge in graph.outgoing_edges(owner_nid) {
        if edge.kind != crate::model::GraphEdgeKind::Extends || !edge.is_resolved() {
            continue;
        }
        if let Some(base) = graph.get_node(edge.target)
            && let Some(hit) =
                resolve_ts_member(&base.label, member, source_file, file_imports, graph, depth + 1)
        {
            return Some(hit);
        }
    }
    None
}

/// Resolves a TS/JS import specifier into a repository-relative file path.
pub fn resolve_module_specifier(
    source_file: &str,
    specifier: &str,
    graph: &CodeGraph,
    rules: &TsConfigRules,
) -> Option<String> {
    if specifier.starts_with('.') {
        let base_dir = source_file.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
        let joined = normalize_join_rel(base_dir, specifier);
        return probe_ts_extensions(&joined, graph);
    }

    for (pattern, replacements) in &rules.paths {
        if let Some(captured) = match_wildcard(pattern, specifier) {
            for repl in replacements {
                let expanded = repl.replace('*', captured);
                let base = rules.base_url.as_deref().unwrap_or("");
                let joined = join_normalized(base, &expanded);
                if let Some(found) = probe_ts_extensions(&joined, graph) {
                    return Some(found);
                }
            }
        }
    }

    if let Some(base) = &rules.base_url {
        let joined = join_normalized(base, specifier);
        if let Some(found) = probe_ts_extensions(&joined, graph) {
            return Some(found);
        }
    }

    probe_ts_extensions(specifier, graph)
}

fn probe_ts_extensions(stem: &str, graph: &CodeGraph) -> Option<String> {
    let clean = stem.trim_end_matches('/');
    for ext in TS_EXTENSIONS {
        let candidate = format!("{clean}{ext}");
        if graph.file_hashes.contains_key(&candidate) {
            return Some(candidate);
        }
    }
    EMITTED_TO_SOURCE.iter().find_map(|(emitted, sources)| {
        let base = clean.strip_suffix(emitted)?;
        sources
            .iter()
            .map(|src| format!("{base}{src}"))
            .find(|candidate| graph.file_hashes.contains_key(candidate))
    })
}

fn match_wildcard<'a>(pattern: &str, text: &'a str) -> Option<&'a str> {
    if let Some((prefix, suffix)) = pattern.split_once('*') {
        if text.starts_with(prefix)
            && text.ends_with(suffix)
            && text.len() >= prefix.len() + suffix.len()
        {
            return Some(&text[prefix.len()..text.len() - suffix.len()]);
        }
        None
    } else {
        (pattern == text).then_some("")
    }
}
