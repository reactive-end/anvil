//! Shortest path and architectural node explanation.

use std::collections::VecDeque;

use rustc_hash::{FxHashMap, FxHashSet};
use serde::Serialize;

use crate::model::{CodeGraph, GraphEdgeKind, GraphNode, NodeId};
use crate::query::resolve_target_node;

const GOD_NODE_DEGREE_THRESHOLD: usize = 12;

/// Directed edge step in a shortest path between two graph nodes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PathStep {
    pub from: String,
    pub to: String,
    pub kind: GraphEdgeKind,
    pub line: u32,
}

/// Shortest-path result between two symbols or files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PathResult {
    pub from: String,
    pub to: String,
    pub steps: Vec<PathStep>,
}

/// Neighbor summary for `explain`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NeighborEdge {
    pub node_id: String,
    pub file: String,
    pub kind: GraphEdgeKind,
    pub line: u32,
    /// The member of the explained file or class this edge belongs to, when it is not the node
    /// itself (`Orchestrator.load` for a call made inside that method).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
}

/// Comprehensive architectural explanation for a file or symbol node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExplainResult {
    pub node: GraphNode,
    pub incoming: Vec<NeighborEdge>,
    pub outgoing: Vec<NeighborEdge>,
    pub community: Option<usize>,
    pub is_god_node: bool,
}

/// Finds the shortest directed path between `from` and `to` (resolved by ID, file path, or symbol).
pub fn shortest_path(graph: &CodeGraph, from: &str, to: &str) -> Option<PathResult> {
    let start_id = resolve_target_node(graph, from)?;
    let goal_id = resolve_target_node(graph, to)?;
    if start_id == goal_id {
        let id_str = graph.get_node(start_id)?.id.clone();
        return Some(PathResult { from: id_str.clone(), to: id_str, steps: Vec::new() });
    }

    let mut queue = VecDeque::new();
    let mut visited: FxHashSet<NodeId> = FxHashSet::default();
    let mut parent: FxHashMap<NodeId, (NodeId, GraphEdgeKind, u32)> = FxHashMap::default();
    queue.push_back(start_id);
    visited.insert(start_id);

    while let Some(curr) = queue.pop_front() {
        let Some(edge_idxs) = graph.forward_adj.get(curr as usize) else {
            continue;
        };
        for &idx in edge_idxs {
            let Some(edge) = graph.edges.get(idx as usize) else {
                continue;
            };
            if !edge.is_resolved() {
                continue;
            }
            if visited.insert(edge.target) {
                parent.insert(edge.target, (curr, edge.kind, edge.line));
                if edge.target == goal_id {
                    return Some(reconstruct_path(graph, start_id, goal_id, &parent));
                }
                queue.push_back(edge.target);
            }
        }
    }
    None
}

fn reconstruct_path(
    graph: &CodeGraph,
    start_id: NodeId,
    goal_id: NodeId,
    parent: &FxHashMap<NodeId, (NodeId, GraphEdgeKind, u32)>,
) -> PathResult {
    let mut steps = Vec::new();
    let mut cur = goal_id;
    while cur != start_id {
        let Some(&(prev, kind, line)) = parent.get(&cur) else {
            break;
        };
        let from_str = graph.get_node(prev).map_or_else(String::new, |n| n.id.clone());
        let to_str = graph.get_node(cur).map_or_else(String::new, |n| n.id.clone());
        steps.push(PathStep { from: from_str, to: to_str, kind, line });
        cur = prev;
    }
    steps.reverse();
    PathResult {
        from: graph.get_node(start_id).map_or_else(String::new, |n| n.id.clone()),
        to: graph.get_node(goal_id).map_or_else(String::new, |n| n.id.clone()),
        steps,
    }
}

/// Returns incoming/outgoing neighbors, community, and O(1) degree god-node status.
///
/// A file or class also reports what its members use and who uses them (a call made inside
/// `Orchestrator.load` is an outgoing edge of `Orchestrator` and of its file), leaving out edges
/// between its own members. Dependencies come first, `Contains` last.
pub fn explain(graph: &CodeGraph, symbol_or_file: &str) -> Option<ExplainResult> {
    let nid = resolve_target_node(graph, symbol_or_file)?;
    let node = graph.get_node(nid)?.clone();
    let members = members_of(graph, nid);
    let inside: FxHashSet<NodeId> = members.iter().copied().collect();

    let mut non_contain = 0usize;
    let mut incoming = Vec::new();
    let mut outgoing = Vec::new();
    let mut seen: FxHashSet<(bool, String, GraphEdgeKind, Option<String>)> = FxHashSet::default();
    for &member in &members {
        let via = (member != nid).then(|| member_label(graph, member)).flatten();
        for e in graph.incoming_edges(member) {
            if e.kind == GraphEdgeKind::Contains && member != nid || inside.contains(&e.source) {
                continue;
            }
            if member == nid && e.kind != GraphEdgeKind::Contains {
                non_contain += 1;
            }
            let Some(src) = graph.get_node(e.source) else { continue };
            if seen.insert((false, src.id.clone(), e.kind, via.clone())) {
                incoming.push(NeighborEdge {
                    node_id: src.id.clone(),
                    file: src.file.clone(),
                    kind: e.kind,
                    line: e.line,
                    via: via.clone(),
                });
            }
        }
        for e in graph.outgoing_edges(member) {
            let own_contains = e.kind == GraphEdgeKind::Contains && member == nid;
            if e.kind == GraphEdgeKind::Contains && !own_contains
                || !own_contains && e.is_resolved() && inside.contains(&e.target)
            {
                continue;
            }
            if member == nid && e.kind != GraphEdgeKind::Contains {
                non_contain += 1;
            }
            let (node_id, file) = if e.is_resolved() {
                let Some(tgt) = graph.get_node(e.target) else { continue };
                (tgt.id.clone(), tgt.file.clone())
            } else {
                let Some(ext) = graph.external_str(e.target) else { continue };
                (format!("ext:{ext}"), String::new())
            };
            if seen.insert((true, node_id.clone(), e.kind, via.clone())) {
                outgoing.push(NeighborEdge {
                    node_id,
                    file,
                    kind: e.kind,
                    line: e.line,
                    via: via.clone(),
                });
            }
        }
    }
    incoming.sort_by(neighbor_order);
    outgoing.sort_by(neighbor_order);
    let is_god_node = non_contain >= GOD_NODE_DEGREE_THRESHOLD;

    Some(ExplainResult { community: node.community, node, incoming, outgoing, is_god_node })
}

/// `root` and everything it contains, transitively (a file's classes and their methods).
fn members_of(graph: &CodeGraph, root: NodeId) -> Vec<NodeId> {
    let mut out = vec![root];
    let mut idx = 0;
    while idx < out.len() {
        for e in graph.outgoing_edges(out[idx]) {
            if e.kind == GraphEdgeKind::Contains && e.is_resolved() && !out.contains(&e.target) {
                out.push(e.target);
            }
        }
        idx += 1;
    }
    out
}

/// `Class.method` for a symbol node, its label otherwise.
fn member_label(graph: &CodeGraph, member: NodeId) -> Option<String> {
    let node = graph.get_node(member)?;
    Some(node.id.rsplit_once("::").map_or_else(|| node.label.clone(), |(_, q)| q.to_owned()))
}

/// Internal dependencies, then external ones, then `Contains`; by file and line within each.
fn neighbor_order(a: &NeighborEdge, b: &NeighborEdge) -> std::cmp::Ordering {
    let rank = |e: &NeighborEdge| {
        (
            e.kind == GraphEdgeKind::Contains,
            e.node_id.starts_with("ext:"),
            e.kind == GraphEdgeKind::Imports,
        )
    };
    rank(a).cmp(&rank(b)).then_with(|| a.file.cmp(&b.file)).then(a.line.cmp(&b.line))
}
