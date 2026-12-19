//! Incremental file removal and `u32` slot tombstoning helpers for `builder`.

use rustc_hash::FxHashMap;

use crate::model::{CodeGraph, GraphEdgeKind, GraphNode, INVALID_NODE_ID, NodeId, NodeKind};

pub(crate) fn remove_file_incremental(
    graph: &mut CodeGraph,
    rel: &str,
) -> (bool, FxHashMap<String, NodeId>) {
    let had_hash = graph.file_hashes.remove(rel).is_some();
    graph.file_stats.remove(rel);
    let mut removed_slots = FxHashMap::default();
    let Some(removed_nids) = graph.file_nodes.remove(rel) else {
        return (had_hash, removed_slots);
    };
    if let Some(pkg) = graph.file_packages.remove(rel)
        && let Some(files) = graph.kotlin_packages.get_mut(&pkg)
    {
        files.retain(|f| f != rel);
    }

    for nid in removed_nids {
        let idx = nid as usize;
        if let Some(node) = graph.nodes.get_mut(idx)
            && !node.is_tombstone()
        {
            if node.kind == NodeKind::Semantic {
                graph.semantic_index.remove(&node.id);
            }
            remove_from_symbol_index(
                &mut graph.symbol_index,
                &mut graph.angular_selectors,
                nid,
                node,
            );
            let old_id = std::mem::take(&mut node.id);
            node.file.clear();
            node.label.clear();
            graph.tombstone_nodes += 1;
            removed_slots.insert(old_id, nid);
        }
        if let Some(out_slot) = graph.forward_adj.get_mut(idx) {
            let out_idxs = std::mem::take(out_slot);
            for e_idx in out_idxs {
                if let Some(edge) = graph.edges.get_mut(e_idx as usize) {
                    if edge.is_resolved()
                        && let Some(rev) = graph.reverse_adj.get_mut(edge.target as usize)
                    {
                        rev.retain(|&i| i != e_idx);
                    }
                    edge.source = INVALID_NODE_ID;
                    graph.tombstone_edges += 1;
                }
            }
        }
        detach_exposed_route_edges(graph, idx);
    }
    (true, removed_slots)
}

/// Detaches incoming `ExposesRoute` edges (`route_nid -> file_nid`) so renamed or shifted
/// endpoints never persist as stale edges across incremental updates. The virtual `route:`
/// node itself stays alive so callers' `CallsRoute` edges survive when the route is re-emitted.
fn detach_exposed_route_edges(graph: &mut CodeGraph, idx: usize) {
    let mut stale_routes = Vec::new();
    if let Some(rev_slot) = graph.reverse_adj.get_mut(idx) {
        rev_slot.retain(|&e_idx| {
            let is_route = graph
                .edges
                .get(e_idx as usize)
                .is_some_and(|e| !e.is_tombstone() && e.kind == GraphEdgeKind::ExposesRoute);
            if is_route {
                stale_routes.push(e_idx);
                false
            } else {
                true
            }
        });
    }
    for e_idx in stale_routes {
        let route_nid = graph.edges[e_idx as usize].source;
        if let Some(fwd) = graph.forward_adj.get_mut(route_nid as usize) {
            fwd.retain(|&i| i != e_idx);
        }
        graph.edges[e_idx as usize].source = INVALID_NODE_ID;
        graph.tombstone_edges += 1;
    }
}

pub(crate) fn finalize_unused_slots(graph: &mut CodeGraph, unused: FxHashMap<String, NodeId>) {
    for (old_id, nid) in unused {
        let Some(rev_slot) = graph.reverse_adj.get_mut(nid as usize) else {
            continue;
        };
        let in_idxs = std::mem::take(rev_slot);
        let mut retarget_edges = Vec::new();
        for e_idx in in_idxs {
            if let Some(edge) = graph.edges.get_mut(e_idx as usize)
                && !edge.is_tombstone()
            {
                if edge.kind == GraphEdgeKind::ExposesRoute {
                    edge.source = INVALID_NODE_ID;
                    graph.tombstone_edges += 1;
                } else {
                    retarget_edges.push(e_idx);
                }
            }
        }
        if !retarget_edges.is_empty() {
            let ext = graph.intern_external(&old_id);
            for e_idx in retarget_edges {
                graph.edges[e_idx as usize].target = ext;
            }
        }
    }
}

fn remove_from_symbol_index(
    symbol_index: &mut FxHashMap<String, Vec<NodeId>>,
    angular_selectors: &mut FxHashMap<String, NodeId>,
    nid: NodeId,
    node: &GraphNode,
) {
    if node.kind != NodeKind::Symbol {
        return;
    }
    if let Some(vec) = symbol_index.get_mut(&node.label) {
        vec.retain(|&x| x != nid);
    }
    if node.signature.as_deref() == Some("angular_selector") {
        angular_selectors.remove(&node.label);
    }
}
