//! Terraform and shell edges: a Terraform reference (`tf:module.server`) names a block of the
//! same folder, a module source (`tfdir:modules/server`) every `.tf` file of its folder, and a
//! script (`script:deploy.sh`, `dir:envs/dev`) the file or folder it runs, found next to the
//! script, from the repository root, or by a file name no other file shares.

use anvil_core::traits::{EdgeKind, EdgeRef};
use rustc_hash::FxHashMap;

use crate::model::{CodeGraph, NodeId};
use crate::resolvers::join_normalized;

/// Most files one `cd`/`-chdir` edge fans out to.
const MAX_DIR_FAN_OUT: usize = 64;

/// Files by folder and by file name.
#[derive(Debug, Clone, Default)]
pub struct InfraIndex {
    by_dir: FxHashMap<String, Vec<String>>,
    by_name: FxHashMap<String, Vec<String>>,
}

impl InfraIndex {
    pub fn from_graph(graph: &CodeGraph) -> Self {
        let mut index = Self::default();
        for file in graph.file_hashes.keys() {
            let (dir, name) = file.rsplit_once('/').unwrap_or(("", file.as_str()));
            index.by_dir.entry(dir.to_owned()).or_default().push(file.clone());
            index.by_name.entry(name.to_owned()).or_default().push(file.clone());
        }
        for files in index.by_dir.values_mut().chain(index.by_name.values_mut()) {
            files.sort();
        }
        index
    }

    fn files_in(&self, dir: &str) -> &[String] {
        self.by_dir.get(dir.trim_end_matches('/')).map_or(&[], Vec::as_slice)
    }

    /// The `.tf` files of `dir`; when it holds none (a script `cd`s into `envs/dev/$1`), those of
    /// every folder below it, at most [`MAX_DIR_FAN_OUT`].
    fn terraform_under(&self, dir: &str) -> Vec<String> {
        let direct: Vec<String> =
            self.files_in(dir).iter().filter(|f| is_terraform(f)).cloned().collect();
        if !direct.is_empty() || dir.is_empty() {
            return direct;
        }
        let prefix = format!("{}/", dir.trim_end_matches('/'));
        let mut below: Vec<String> = self
            .by_dir
            .iter()
            .filter(|(d, _)| d.starts_with(&prefix))
            .flat_map(|(_, files)| files.iter().filter(|f| is_terraform(f)).cloned())
            .collect();
        below.sort();
        below.truncate(MAX_DIR_FAN_OUT);
        below
    }
}

/// Every file an edge stands for: one, or a whole folder for a module source or `-chdir`.
pub fn resolve_infra_edge(edge: &EdgeRef, graph: &CodeGraph, index: &InfraIndex) -> Vec<NodeId> {
    let target = edge.target_path_or_symbol.trim();
    let source_dir = edge.source_file.rsplit_once('/').map_or("", |(dir, _)| dir);
    let files: Vec<String> = if let Some(dir) = target.strip_prefix("tfdir:") {
        index.files_in(dir).iter().filter(|f| is_terraform(f)).cloned().collect()
    } else if let Some(dir) = target.strip_prefix("dir:") {
        [join_normalized(source_dir, dir), normalize(dir)]
            .iter()
            .map(|d| index.terraform_under(d))
            .find(|files| !files.is_empty())
            .unwrap_or_default()
    } else if let Some(path) = target.strip_prefix("script:") {
        script_file(path, source_dir, graph, index).into_iter().collect()
    } else if let Some(address) = target.strip_prefix("tf:") {
        return terraform_block(address, source_dir, graph, index).into_iter().collect();
    } else if edge.kind == EdgeKind::Calls {
        let id = CodeGraph::symbol_node_id(&edge.source_file, target);
        return graph.node_by_id(&id).map(|(nid, _)| nid).into_iter().collect();
    } else {
        Vec::new()
    };
    files
        .iter()
        .filter_map(|f| graph.node_by_id(&CodeGraph::file_node_id(f)).map(|(nid, _)| nid))
        .collect()
}

/// The block `address` defines in one of the `.tf` files of `dir` (a Terraform module).
fn terraform_block(
    address: &str,
    dir: &str,
    graph: &CodeGraph,
    index: &InfraIndex,
) -> Option<NodeId> {
    index.files_in(dir).iter().filter(|f| is_terraform(f)).find_map(|file| {
        graph.node_by_id(&CodeGraph::symbol_node_id(file, address)).map(|(nid, _)| nid)
    })
}

/// The file a script names: next to the script, from the root, or by a unique file name.
fn script_file(
    path: &str,
    source_dir: &str,
    graph: &CodeGraph,
    index: &InfraIndex,
) -> Option<String> {
    let path = normalize(path);
    for candidate in [join_normalized(source_dir, &path), path.clone()] {
        if graph.file_hashes.contains_key(&candidate) {
            return Some(candidate);
        }
    }
    let name = path.rsplit('/').next()?;
    match index.by_name.get(name).map(Vec::as_slice) {
        Some([only]) => Some(only.clone()),
        Some(many) => {
            // Several files share the name: the one whose path ends like the written one.
            let tail = path.trim_start_matches("../").trim_start_matches("./");
            let mut matching = many.iter().filter(|f| f.ends_with(tail));
            let first = matching.next()?;
            matching.next().is_none().then(|| first.clone())
        }
        None => None,
    }
}

fn normalize(path: &str) -> String {
    join_normalized("", path.trim_start_matches("./"))
}

fn is_terraform(file: &str) -> bool {
    file.ends_with(".tf")
}
