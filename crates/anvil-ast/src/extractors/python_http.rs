//! Python HTTP client (`httpx`, `requests`, class-scoped `base_url` wrappers) route extraction.

use anvil_core::traits::EdgeKind;
use tree_sitter::Node;

use crate::extractors::ExtractState;
use crate::extractors::http_route::{join_route_paths, normalize_route_target};

/// Emits `EdgeKind::CallsRoute` when `call_node` invokes an HTTP client or a same-class
/// `self.<helper>(method, path)` wrapping `httpx.Client(base_url=...)`.
pub fn extract_http_call(
    call_node: Node<'_>,
    callee: &str,
    caller: Option<&str>,
    state: &ExtractState<'_>,
    out_edges: &mut Vec<(Option<String>, String, EdgeKind, u32)>,
) {
    let Some((recv, method_attr)) = callee.rsplit_once('.') else {
        return;
    };
    let Some(args) = call_node.child_by_field_name("arguments") else {
        return;
    };
    let line = ExtractState::line_of(call_node);

    let route = if is_http_receiver(recv) {
        direct_http_route(method_attr, args, state).map(|(m, path)| {
            if let Some(attr) = recv.strip_prefix("self.")
                && let Some(base) = class_client_base_url(call_node, attr, state)
                && !path.starts_with("http://")
                && !path.starts_with("https://")
            {
                (m, join_route_paths(&base, &path))
            } else {
                (m, path)
            }
        })
    } else if recv == "self" {
        helper_http_route(call_node, method_attr, args, state)
    } else {
        None
    };

    if let Some((method, path)) = route
        && path.contains('/')
        && let Some(target) = normalize_route_target(&method, &path)
    {
        out_edges.push((caller.map(str::to_owned), target, EdgeKind::CallsRoute, line));
    }
}

fn is_http_receiver(recv: &str) -> bool {
    let last = recv.rsplit('.').next().unwrap_or(recv).to_ascii_lowercase();
    matches!(last.as_str(), "requests" | "httpx" | "client" | "session" | "http" | "_http")
        || last.ends_with("_http")
        || last.ends_with("_client")
}

fn direct_http_route(
    verb: &str,
    args: Node<'_>,
    state: &ExtractState<'_>,
) -> Option<(String, String)> {
    if matches!(verb, "get" | "post" | "put" | "patch" | "delete" | "head" | "options") {
        let url = positional_arg(args, 0)?;
        let path = extract_py_url(url, state)?;
        return Some((verb.to_ascii_uppercase(), path));
    }
    if verb == "request" {
        let method = extract_py_string(positional_arg(args, 0)?, state)?;
        let url = positional_arg(args, 1)?;
        let path = extract_py_url(url, state)?;
        return Some((method.to_ascii_uppercase(), path));
    }
    None
}

fn helper_http_route(
    call_node: Node<'_>,
    helper_name: &str,
    args: Node<'_>,
    state: &ExtractState<'_>,
) -> Option<(String, String)> {
    let method = extract_py_string(positional_arg(args, 0)?, state)?;
    if !matches!(
        method.to_ascii_uppercase().as_str(),
        "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS"
    ) {
        return None;
    }
    let path_node = positional_arg(args, 1)?;
    let subpath = extract_py_url(path_node, state)?;
    let cls = enclosing_class_node(call_node)?;
    let http_attr = helper_http_attr(cls, helper_name, state)?;
    let base = class_client_base_url(call_node, &http_attr, state)?;
    let full = if subpath.is_empty() { base } else { join_route_paths(&base, &subpath) };
    Some((method.to_ascii_uppercase(), full))
}

fn positional_arg(args: Node<'_>, index: usize) -> Option<Node<'_>> {
    let mut cursor = args.walk();
    args.named_children(&mut cursor).filter(|c| c.kind() != "keyword_argument").nth(index)
}

fn enclosing_class_node(node: Node<'_>) -> Option<Node<'_>> {
    let mut cur = node.parent();
    while let Some(parent) = cur {
        if parent.kind() == "class_definition" {
            return Some(parent);
        }
        cur = parent.parent();
    }
    None
}

fn helper_http_attr(cls: Node<'_>, helper_name: &str, state: &ExtractState<'_>) -> Option<String> {
    let body = cls.child_by_field_name("body")?;
    let mut cursor = body.walk();
    for item in body.named_children(&mut cursor) {
        if item.kind() != "function_definition" {
            continue;
        }
        if item
            .child_by_field_name("name")
            .is_some_and(|n| state.node_text(n).trim() == helper_name)
        {
            return find_self_http_request_attr(item, state);
        }
    }
    None
}

fn find_self_http_request_attr(node: Node<'_>, state: &ExtractState<'_>) -> Option<String> {
    let mut stack = vec![node];
    while let Some(cur) = stack.pop() {
        if cur.kind() == "call"
            && let Some(fn_node) = cur.child_by_field_name("function")
            && let Some((recv, verb)) = state.node_text(fn_node).trim().rsplit_once('.')
            && verb == "request"
            && let Some(attr) = recv.strip_prefix("self.")
            && is_http_receiver(attr)
        {
            return Some(attr.to_owned());
        }
        let mut cursor = cur.walk();
        stack.extend(cur.named_children(&mut cursor));
    }
    None
}

fn class_client_base_url(
    call_node: Node<'_>,
    attr_name: &str,
    state: &ExtractState<'_>,
) -> Option<String> {
    let cls = enclosing_class_node(call_node)?;
    let body = cls.child_by_field_name("body")?;
    let target_lhs = format!("self.{attr_name}");
    let mut cursor = body.walk();
    for item in body.named_children(&mut cursor) {
        if item.kind() != "function_definition"
            || !item
                .child_by_field_name("name")
                .is_some_and(|n| state.node_text(n).trim() == "__init__")
        {
            continue;
        }
        if let Some(url) = scan_init_base_url(item, &target_lhs, state) {
            return Some(url);
        }
    }
    None
}

fn scan_init_base_url(
    node: Node<'_>,
    target_lhs: &str,
    state: &ExtractState<'_>,
) -> Option<String> {
    let mut stack = vec![node];
    while let Some(cur) = stack.pop() {
        if cur.kind() == "assignment"
            && cur
                .child_by_field_name("left")
                .is_some_and(|l| state.node_text(l).trim() == target_lhs)
            && let Some(rhs) = cur.child_by_field_name("right")
            && rhs.kind() == "call"
            && let Some(args) = rhs.child_by_field_name("arguments")
            && let Some(base_node) = find_kwarg(args, "base_url", state)
        {
            return extract_py_url(base_node, state);
        }
        let mut cursor = cur.walk();
        stack.extend(cur.named_children(&mut cursor));
    }
    None
}

fn find_kwarg<'a>(args: Node<'a>, key: &str, state: &ExtractState<'_>) -> Option<Node<'a>> {
    let mut cursor = args.walk();
    for arg in args.named_children(&mut cursor) {
        if arg.kind() == "keyword_argument"
            && arg.child_by_field_name("name").is_some_and(|n| state.node_text(n).trim() == key)
        {
            return arg.child_by_field_name("value");
        }
    }
    None
}

fn extract_py_string(node: Node<'_>, state: &ExtractState<'_>) -> Option<String> {
    if node.kind() != "string" {
        return None;
    }
    let raw = state.node_text(node).trim();
    let stripped = raw.trim_start_matches(['r', 'R', 'u', 'U', 'b', 'B']);
    Some(ExtractState::unquote(stripped).to_owned())
}

fn extract_py_url(node: Node<'_>, state: &ExtractState<'_>) -> Option<String> {
    if node.kind() == "identifier" {
        return resolve_module_const(node, state.node_text(node).trim(), state);
    }
    if node.kind() != "string" {
        return None;
    }
    let raw = state.node_text(node).trim();
    let is_fstring = raw.starts_with(['f', 'F']);
    let body = raw.trim_start_matches(['f', 'F', 'r', 'R', 'u', 'U', 'b', 'B']);
    let unquoted = ExtractState::unquote(body);
    if !is_fstring {
        return Some(unquoted.to_owned());
    }
    Some(expand_fstring(unquoted, node, state))
}

fn expand_fstring(body: &str, anchor: Node<'_>, state: &ExtractState<'_>) -> String {
    let mut out = String::new();
    let mut rest = body;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after_open = &rest[open + 1..];
        let Some(close) = after_open.find('}') else {
            break;
        };
        let expr = after_open[..close].trim();
        if let Some(val) = resolve_module_const(anchor, expr, state) {
            out.push_str(&val);
        } else if !out.is_empty() {
            out.push_str(":param");
        }
        rest = &after_open[close + 1..];
    }
    out.push_str(rest);
    out
}

fn resolve_module_const(anchor: Node<'_>, name: &str, state: &ExtractState<'_>) -> Option<String> {
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    let mut root = anchor;
    while let Some(parent) = root.parent() {
        root = parent;
    }
    let mut cursor = root.walk();
    for stmt in root.named_children(&mut cursor) {
        let assign =
            if stmt.kind() == "expression_statement" { stmt.named_child(0) } else { Some(stmt) };
        let Some(assign) = assign.filter(|a| a.kind() == "assignment") else {
            continue;
        };
        if assign.child_by_field_name("left").is_some_and(|l| state.node_text(l).trim() == name)
            && let Some(rhs) = assign.child_by_field_name("right")
        {
            return extract_py_string(rhs, state);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use anvil_core::config::AnvilConfig;
    use anvil_core::traits::EdgeKind;

    use crate::analyze_file;

    #[test]
    fn httpx_base_url_helper_emits_calls_route() {
        let src = r#"import httpx

RUTA_TRABAJOS = '/v1/analytics/worker/jobs'

class BackendCliente:
    def __init__(self, base_url: str, job_id: str):
        self._http = httpx.Client(base_url=f"{base_url}{RUTA_TRABAJOS}/{job_id}")

    def guardar_caso(self, cuerpo: dict):
        return self._pedir('POST', '/cases', cuerpo)

    def _pedir(self, metodo: str, ruta: str, cuerpo: dict | None = None):
        return self._http.request(metodo, ruta, json=cuerpo)
"#;
        let facts = analyze_file(Path::new("worker/backend.py"), src, &AnvilConfig::default())
            .expect("analyze");
        let routes: Vec<_> = facts
            .edges
            .iter()
            .filter(|e| e.kind == EdgeKind::CallsRoute)
            .map(|e| e.target_path_or_symbol.as_str())
            .collect();
        let calls: Vec<_> = facts
            .edges
            .iter()
            .filter(|e| e.kind == EdgeKind::Calls)
            .map(|e| e.target_path_or_symbol.as_str())
            .collect();
        assert_eq!(
            routes,
            vec!["route:POST /v1/analytics/worker/jobs/:param/cases"],
            "calls: {calls:?}"
        );
    }
}
