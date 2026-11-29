//! Laravel-specific AST extraction: routes (`Route::*`), Blade views, Inertia, Livewire, and DI bindings.

use anvil_core::traits::EdgeKind;
use tree_sitter::Node;

use crate::extractors::ExtractState;
use crate::extractors::http_route::{join_route_paths, normalize_route_target};

use super::{clean_php_name, enclosing_callable};

mod routes;

use routes::*;

/// Handles `Route::*`, `Inertia::render`, `View::make`, and `Livewire::*` static calls.
pub fn visit_scoped_call(node: Node<'_>, state: &mut ExtractState<'_>) {
    let (Some(scope), Some(name_node)) =
        (node.child_by_field_name("scope"), node.child_by_field_name("name"))
    else {
        return;
    };
    let scope_short = clean_php_name(state.node_text(scope));
    let scope_tail = scope_short.rsplit('\\').next().unwrap_or(&scope_short);
    let method = state.node_text(name_node).trim();
    let args = node.child_by_field_name("arguments");

    match scope_tail {
        "Route" => handle_route_call(node, method, args, state),
        "Inertia" if method == "render" => {
            emit_template_from_first_arg(node, args, "inertia", state)
        }
        "View" if method == "make" => emit_template_from_first_arg(node, args, "blade", state),
        "Livewire" if matches!(method, "component" | "test") => {
            emit_template_from_first_arg(node, args, "livewire", state);
        }
        _ => {}
    }
}

/// Handles `view('...')` and `inertia('...')` global helper calls.
pub fn visit_function_call(node: Node<'_>, state: &mut ExtractState<'_>) {
    let Some(func) = node.child_by_field_name("function") else {
        return;
    };
    let fname = clean_php_name(state.node_text(func));
    let args = node.child_by_field_name("arguments");
    match fname.as_str() {
        "view" => emit_template_from_first_arg(node, args, "blade", state),
        "inertia" => emit_template_from_first_arg(node, args, "inertia", state),
        _ => {}
    }
}

/// Handles `$this->app->bind(...)`/`singleton(...)`/`scoped(...)` and chained `Route::...->get(...)`.
pub fn visit_member_call(node: Node<'_>, state: &mut ExtractState<'_>) {
    let Some(name_node) = node.child_by_field_name("name") else {
        return;
    };
    let method = state.node_text(name_node).trim();
    let args = node.child_by_field_name("arguments");

    if matches!(method, "bind" | "singleton" | "scoped" | "bindIf" | "singletonIf") {
        extract_container_binding(node, args, state);
        return;
    }

    if is_laravel_route_method(method) && receiver_starts_with_route(node, state) {
        handle_route_call(node, method, args, state);
    }
}

fn is_laravel_route_method(method: &str) -> bool {
    matches!(
        method,
        "get"
            | "post"
            | "put"
            | "patch"
            | "delete"
            | "options"
            | "any"
            | "match"
            | "apiResource"
            | "resource"
            | "view"
            | "inertia"
    )
}

fn receiver_starts_with_route(node: Node<'_>, state: &ExtractState<'_>) -> bool {
    let mut cur = node.child_by_field_name("object");
    while let Some(obj) = cur {
        match obj.kind() {
            "scoped_call_expression" => {
                if let Some(scope) = obj.child_by_field_name("scope") {
                    let s = clean_php_name(state.node_text(scope));
                    return s.rsplit('\\').next() == Some("Route");
                }
                return false;
            }
            "member_call_expression" => cur = obj.child_by_field_name("object"),
            _ => return false,
        }
    }
    false
}

fn extract_container_binding(node: Node<'_>, args: Option<Node<'_>>, state: &mut ExtractState<'_>) {
    let Some(arg_list) = args else {
        return;
    };
    let exprs = collect_argument_exprs(arg_list);
    if exprs.len() < 2 {
        return;
    }
    let line = ExtractState::line_of(node);
    let source = enclosing_callable(node, state);
    if let Some(abstract_cls) = extract_class_const(exprs[0], state) {
        state.push_edge(source.clone(), abstract_cls, EdgeKind::Provides, line);
    }
    if let Some(concrete_cls) = extract_class_const(exprs[1], state) {
        state.push_edge(source, concrete_cls, EdgeKind::Provides, line);
    }
}

fn emit_template_from_first_arg(
    node: Node<'_>,
    args: Option<Node<'_>>,
    scheme: &str,
    state: &mut ExtractState<'_>,
) {
    let Some(arg_list) = args else {
        return;
    };
    let Some(first) = collect_argument_exprs(arg_list).into_iter().next() else {
        return;
    };
    let Some(name) = extract_php_string(first, state) else {
        return;
    };
    if !name.is_empty() {
        state.push_edge(
            enclosing_callable(node, state),
            format!("{scheme}:{name}"),
            EdgeKind::RendersTemplate,
            ExtractState::line_of(node),
        );
    }
}

fn collect_argument_exprs<'a>(arg_list: Node<'a>) -> Vec<Node<'a>> {
    let mut out = Vec::new();
    let mut cursor = arg_list.walk();
    for child in arg_list.named_children(&mut cursor) {
        if child.kind() == "argument" {
            let mut a_cursor = child.walk();
            // Skip optional named-argument label (`name: expr`) and pick the value expression.
            let expr = child.named_children(&mut a_cursor).last();
            if let Some(e) = expr {
                out.push(e);
            }
        }
    }
    out
}

fn collect_array_values<'a>(arr: Node<'a>) -> Vec<Node<'a>> {
    let mut out = Vec::new();
    let mut cursor = arr.walk();
    for child in arr.named_children(&mut cursor) {
        if child.kind() == "array_element_initializer" {
            let mut e_cursor = child.walk();
            if let Some(val) = child.named_children(&mut e_cursor).last() {
                out.push(val);
            }
        }
    }
    out
}

fn extract_array_key_string(
    arr: Node<'_>,
    wanted_key: &str,
    state: &ExtractState<'_>,
) -> Option<String> {
    if arr.kind() != "array_creation_expression" {
        return None;
    }
    let mut cursor = arr.walk();
    for child in arr.named_children(&mut cursor) {
        if child.kind() != "array_element_initializer" {
            continue;
        }
        let mut parts = Vec::new();
        let mut e_cursor = child.walk();
        for p in child.named_children(&mut e_cursor) {
            parts.push(p);
        }
        if parts.len() == 2 && extract_php_string(parts[0], state).as_deref() == Some(wanted_key) {
            return extract_php_string(parts[1], state);
        }
    }
    None
}

fn extract_string_array(arr: Node<'_>, state: &ExtractState<'_>) -> Vec<String> {
    if arr.kind() != "array_creation_expression" {
        return Vec::new();
    }
    collect_array_values(arr).into_iter().filter_map(|v| extract_php_string(v, state)).collect()
}

fn extract_class_const(node: Node<'_>, state: &ExtractState<'_>) -> Option<String> {
    if node.kind() != "class_constant_access_expression" {
        return None;
    }
    let raw = state.node_text(node).trim();
    let cls = raw.strip_suffix("::class")?;
    let cleaned = clean_php_name(cls);
    (!cleaned.is_empty()).then_some(cleaned)
}

fn extract_php_string(node: Node<'_>, state: &ExtractState<'_>) -> Option<String> {
    match node.kind() {
        "string" => {
            let unquoted = ExtractState::unquote(state.node_text(node)).trim();
            (!unquoted.is_empty()).then(|| unquoted.to_owned())
        }
        "encapsed_string" => {
            let unquoted = ExtractState::unquote(state.node_text(node)).trim();
            if unquoted.is_empty() {
                return None;
            }
            // Convert PHP interpolated route segments like `lookups/{$type}` into `lookups/{type}`.
            let normalized = unquoted.replace("{$", "{").replace('$', "");
            Some(normalized)
        }
        _ => None,
    }
}
