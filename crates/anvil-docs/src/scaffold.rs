//! Planning module concepts from the code graph.

use std::collections::BTreeMap;

use anvil_graph::model::{CodeGraph, NodeKind};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::bundle::Bundle;
use crate::create::NewConcept;
use crate::lang::{self, DocsLanguage};

/// Directories that group packages without being modules themselves.
const CONTAINERS: &[&str] = &["crates", "packages", "apps", "libs", "services"];
/// Conventional source roots, transparent when looking for modules.
const SOURCE_ROOTS: &[&str] = &["src", "lib", "app"];
/// Layer directories of NestJS-style modules.
const LAYERS: &[&str] = &["domain", "application", "infrastructure", "controller"];
/// Directories that hold no module of their own.
const NOISE: &[&str] = &["tests", "test", "__tests__", "fixtures", "benches", "examples", "e2e"];

/// A module the graph shows and a concept could document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModulePlan {
    /// Module path inside the bundle, e.g. `orders` or `anvil-core/config`.
    pub module: String,
    /// Repo-relative glob of the module code.
    pub glob: String,
    /// Repo-relative module root files kept next to the folder (Rust's `config.rs` beside `config/`).
    pub roots: Vec<String>,
    pub files: usize,
    pub exported: usize,
    /// Layer directories found inside the module with their file counts.
    pub layers: Vec<(String, usize)>,
}

impl ModulePlan {
    /// The concept this plan would create, in English.
    pub fn to_concept(&self) -> NewConcept {
        self.to_concept_in(DocsLanguage::En)
    }

    /// The concept this plan would create, its placeholder texts in `lang`.
    pub fn to_concept_in(&self, lang: DocsLanguage) -> NewConcept {
        let layers: Vec<&str> = self.layers.iter().map(|(n, _)| n.as_str()).collect();
        NewConcept {
            module: self.module.clone(),
            paths: std::iter::once(&self.glob).chain(&self.roots).cloned().collect(),
            title: None,
            description: Some(lang::scaffold_summary(lang, self.files, self.exported, &layers)),
            responsibilities: self
                .layers
                .iter()
                .map(|(layer, n)| lang::layer(lang, layer, *n))
                .collect(),
        }
    }
}

/// Position of a file inside its package: the names of the directories that count as levels and the
/// number of path segments each level spans.
struct Logical {
    names: Vec<String>,
    ends: Vec<usize>,
    packaged: bool,
}

fn logical(dirs: &[&str]) -> Logical {
    let mut out = Logical { names: Vec::new(), ends: Vec::new(), packaged: false };
    let mut next = 0;
    let first_is_package = dirs.first().is_some_and(|d| CONTAINERS.contains(d));
    let looks_packaged =
        dirs.len() > 1 && !SOURCE_ROOTS.contains(&dirs[0]) && SOURCE_ROOTS.contains(&dirs[1]);
    if first_is_package || looks_packaged {
        let package_at = usize::from(first_is_package);
        let Some(package) = dirs.get(package_at) else {
            return out;
        };
        out.names.push((*package).to_owned());
        out.ends.push(package_at + 1);
        out.packaged = true;
        next = package_at + 1;
    }
    if dirs.get(next).is_some_and(|d| SOURCE_ROOTS.contains(d)) {
        next += 1;
    }
    for (idx, dir) in dirs.iter().enumerate().skip(next) {
        out.names.push((*dir).to_owned());
        out.ends.push(idx + 1);
    }
    out
}

fn safe_segment(name: &str) -> String {
    let mapped: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.') { c } else { '-' })
        .collect();
    mapped.trim_matches(['.', '-']).to_owned()
}

#[derive(Default)]
struct Group {
    dir: String,
    files: Vec<String>,
    shallow: bool,
    /// Files right inside the package's source root, kept only when the package has no module folder.
    package: bool,
    /// Module root files outside `dir`.
    roots: Vec<String>,
}

/// Plans a concept for every module of `bundle` found in `graph`. `depth` counts levels below the
/// project root, where containers (`crates/`, `packages/`) and source roots (`src/`) are not levels;
/// by default packages are modules when the repository has any, else the folders under `src/`. A
/// module root file next to its folder (Rust's `config.rs` beside `config/`) belongs to that module,
/// and a package without module folders is one module named after the package.
pub fn plan(graph: &CodeGraph, bundle: &Bundle, depth: Option<usize>) -> Vec<ModulePlan> {
    let prefix =
        if bundle.code_root.is_empty() { String::new() } else { format!("{}/", bundle.code_root) };
    let files: Vec<&str> = graph
        .file_hashes
        .keys()
        .filter(|f| !bundle.nested.iter().any(|n| f.starts_with(&format!("{n}/"))))
        .filter_map(|f| f.strip_prefix(prefix.as_str()))
        .collect();
    let mut groups: BTreeMap<String, Group> = BTreeMap::new();
    let mut any_packaged = false;
    let mut placed: Vec<(&str, Logical)> = Vec::new();
    for file in &files {
        let dirs: Vec<&str> = file.split('/').collect::<Vec<_>>();
        let dirs = &dirs[..dirs.len() - 1];
        let level = logical(dirs);
        any_packaged |= level.packaged;
        placed.push((file, level));
    }
    let wanted = depth.unwrap_or(if any_packaged { 2 } else { 1 }).max(1);
    let package = package_name(bundle);
    for (file, level) in &placed {
        assign(&mut groups, file, level, wanted, &package);
    }
    drop_covered(&mut groups);
    attach_module_roots(&mut groups, &files);
    let exported = exported_per_file(graph);
    groups.into_iter().map(|(module, group)| finish(bundle, module, &group, &exported)).collect()
}

/// File names that start a package instead of naming what is inside them.
const ENTRY_STEMS: &[&str] = &["index", "main", "lib", "mod", "__init__", "__main__"];

/// The module of a file [`plan`] leaves out because it sits right in a source root, next to module
/// folders (`src/login.ts` beside `src/orders/`): its own, named after the file, or the package's
/// for an entry point. `None` for a file inside a folder, in another bundle, or of configuration.
pub fn loose_module(bundle: &Bundle, file: &str) -> Option<(String, String)> {
    let rel = match bundle.code_root.as_str() {
        "" => file,
        root => file.strip_prefix(root)?.strip_prefix('/')?,
    };
    if bundle.nested.iter().any(|nested| file.starts_with(&format!("{nested}/"))) {
        return None;
    }
    let mut dirs: Vec<&str> = rel.split('/').collect();
    let name = dirs.pop()?;
    let level = logical(&dirs);
    if level.names.len() > usize::from(level.packaged) {
        return None;
    }
    let (stem, rest) = name.split_once('.')?;
    if rest.contains('.') {
        // `vite.config.ts`, `globals.d.ts`: how the project is built, not what it does.
        return None;
    }
    let own = (!ENTRY_STEMS.contains(&stem)).then(|| safe_segment(stem));
    let module = match (level.names.first().map(|package| safe_segment(package)), own) {
        (Some(package), Some(own)) => format!("{package}/{own}"),
        (Some(package), None) => package,
        (None, Some(own)) => own,
        (None, None) => package_name(bundle),
    };
    (!module.split('/').any(str::is_empty)).then(|| (bundle.project.clone(), module))
}

/// Name of the module holding a package's own files: the last folder of the bundle's code root, or
/// the project for a root bundle.
fn package_name(bundle: &Bundle) -> String {
    let last = bundle.code_root.rsplit('/').next().filter(|s| !s.is_empty());
    safe_segment(last.unwrap_or(&bundle.project))
}

/// Keeps the most specific modules: a shallow group gives way to the modules below it, and the
/// package's own files to any module folder.
fn drop_covered(groups: &mut BTreeMap<String, Group>) {
    let shallow: Vec<String> =
        groups.iter().filter(|(_, g)| g.shallow).map(|(k, _)| k.clone()).collect();
    for key in shallow {
        if groups.keys().any(|other| other.starts_with(&format!("{key}/"))) {
            groups.remove(&key);
        }
    }
    if groups.values().any(|g| !g.package) {
        groups.retain(|_, g| !g.package);
    }
}

/// Rust keeps a module's root file next to its folder (`config.rs` beside `config/`): that file
/// belongs to the module of the folder.
fn attach_module_roots(groups: &mut BTreeMap<String, Group>, files: &[&str]) {
    let grouped: FxHashSet<String> =
        groups.values().flat_map(|g| g.files.iter().cloned()).collect();
    for file in files.iter().filter(|f| !grouped.contains(**f)) {
        let Some((stem, ext)) = file.rsplit_once('.') else {
            continue;
        };
        if ext.contains('/') {
            continue;
        }
        if let Some(group) = groups.values_mut().find(|g| !g.package && g.dir == stem) {
            group.files.push((*file).to_owned());
            group.roots.push((*file).to_owned());
        }
    }
}

fn assign(
    groups: &mut BTreeMap<String, Group>,
    file: &str,
    level: &Logical,
    wanted: usize,
    package: &str,
) {
    let used = level.names.len().min(wanted);
    if used == 0 {
        assign_to_package(groups, file, package);
        return;
    }
    if NOISE.contains(&level.names[used - 1].as_str()) {
        return;
    }
    let key: Vec<String> = level.names[..used].iter().map(|n| safe_segment(n)).collect();
    if key.iter().any(String::is_empty) {
        return;
    }
    let segments: Vec<&str> = file.split('/').collect();
    let dir = segments[..level.ends[used - 1]].join("/");
    let group = groups.entry(key.join("/")).or_default();
    if group.package {
        // A module folder named like its package: the package's own files would be dropped anyway.
        *group = Group::default();
    }
    group.dir = dir;
    group.shallow = used < wanted;
    group.files.push(file.to_owned());
}

/// A file right inside the package's source root (`src/lib.rs`) joins the package's own module.
fn assign_to_package(groups: &mut BTreeMap<String, Group>, file: &str, package: &str) {
    let Some((dir, rest)) = file.split_once('/') else {
        return;
    };
    if package.is_empty() || rest.contains('/') || !SOURCE_ROOTS.contains(&dir) {
        return;
    }
    let group = groups.entry(package.to_owned()).or_insert_with(|| Group {
        dir: dir.to_owned(),
        package: true,
        ..Group::default()
    });
    if group.package && group.dir == dir {
        group.files.push(file.to_owned());
    }
}

fn exported_per_file(graph: &CodeGraph) -> FxHashMap<&str, usize> {
    let mut counts: FxHashMap<&str, usize> = FxHashMap::default();
    for node in graph.nodes.iter().filter(|n| n.kind == NodeKind::Symbol && n.exported) {
        *counts.entry(node.file.as_str()).or_default() += 1;
    }
    counts
}

fn finish(
    bundle: &Bundle,
    module: String,
    group: &Group,
    exported: &FxHashMap<&str, usize>,
) -> ModulePlan {
    let root =
        if bundle.code_root.is_empty() { String::new() } else { format!("{}/", bundle.code_root) };
    let count: usize = group
        .files
        .iter()
        .map(|f| exported.get(format!("{root}{f}").as_str()).copied().unwrap_or(0))
        .sum();
    let mut layers: BTreeMap<String, usize> = BTreeMap::new();
    for file in &group.files {
        let below = file.strip_prefix(&format!("{}/", group.dir)).unwrap_or(file);
        if let Some((first, _)) = below.split_once('/')
            && LAYERS.contains(&first)
        {
            *layers.entry(first.to_owned()).or_default() += 1;
        }
    }
    ModulePlan {
        module,
        glob: format!("{root}{}/**", group.dir),
        roots: group.roots.iter().map(|file| format!("{root}{file}")).collect(),
        files: group.files.len(),
        exported: count,
        layers: layers.into_iter().collect(),
    }
}
