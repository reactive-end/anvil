//! Laravel route registration: verbs, resources, templates, groups, and controller handlers.

use super::*;

pub(super) fn handle_route_call(
    node: Node<'_>,
    method: &str,
    args: Option<Node<'_>>,
    state: &mut ExtractState<'_>,
) {
    let Some(arg_list) = args else {
        return;
    };
    let positional = collect_argument_exprs(arg_list);
    if positional.is_empty() {
        return;
    }
    let line = ExtractState::line_of(node);
    let (prefix, group_controller) = collect_route_context(node, state);

    match method {
        "get" | "post" | "put" | "patch" | "delete" | "options" | "any" => {
            if let Some(subpath) = extract_php_string(positional[0], state) {
                emit_route_edge(method, &prefix, &subpath, line, state);
            }
            if let Some(handler) = positional.get(1) {
                emit_route_handler_call(*handler, group_controller.as_deref(), line, state);
            }
        }
        "match" => {
            handle_match_route(&positional, &prefix, group_controller.as_deref(), line, state)
        }
        "apiResource" | "resource" => {
            if let Some(resource_name) = extract_php_string(positional[0], state) {
                emit_resource_routes(&prefix, &resource_name, method == "resource", line, state);
            }
            if let Some(ctrl) = positional.get(1) {
                emit_route_handler_call(*ctrl, group_controller.as_deref(), line, state);
            }
        }
        "view" => handle_template_route(&positional, &prefix, "blade", line, state),
        "inertia" => handle_template_route(&positional, &prefix, "inertia", line, state),
        _ => {}
    }
}

pub(super) fn handle_match_route(
    positional: &[Node<'_>],
    prefix: &str,
    group_controller: Option<&str>,
    line: u32,
    state: &mut ExtractState<'_>,
) {
    if positional.len() >= 2
        && let Some(subpath) = extract_php_string(positional[1], state)
    {
        for m in extract_string_array(positional[0], state) {
            emit_route_edge(&m, prefix, &subpath, line, state);
        }
    }
    if let Some(handler) = positional.get(2) {
        emit_route_handler_call(*handler, group_controller, line, state);
    }
}

pub(super) fn handle_template_route(
    positional: &[Node<'_>],
    prefix: &str,
    scheme: &str,
    line: u32,
    state: &mut ExtractState<'_>,
) {
    if let Some(subpath) = extract_php_string(positional[0], state) {
        emit_route_edge("GET", prefix, &subpath, line, state);
    }
    if let Some(tpl_arg) = positional.get(1)
        && let Some(name) = extract_php_string(*tpl_arg, state)
    {
        state.push_edge(None, format!("{scheme}:{name}"), EdgeKind::RendersTemplate, line);
    }
}

pub(super) fn emit_route_edge(
    method: &str,
    prefix: &str,
    subpath: &str,
    line: u32,
    state: &mut ExtractState<'_>,
) {
    let full = join_route_paths(prefix, subpath);
    if let Some(target) = normalize_route_target(method, &full) {
        state.push_edge(None, target, EdgeKind::ExposesRoute, line);
    }
}

pub(super) fn emit_resource_routes(
    prefix: &str,
    resource: &str,
    include_web_forms: bool,
    line: u32,
    state: &mut ExtractState<'_>,
) {
    let base = join_route_paths(prefix, resource);
    let item = join_route_paths(&base, "{id}");
    for (m, p) in [
        ("GET", base.as_str()),
        ("POST", base.as_str()),
        ("GET", item.as_str()),
        ("PUT", item.as_str()),
        ("PATCH", item.as_str()),
        ("DELETE", item.as_str()),
    ] {
        if let Some(target) = normalize_route_target(m, p) {
            state.push_edge(None, target, EdgeKind::ExposesRoute, line);
        }
    }
    if include_web_forms {
        let create = join_route_paths(&base, "create");
        let edit = join_route_paths(&item, "edit");
        for p in [create, edit] {
            if let Some(target) = normalize_route_target("GET", &p) {
                state.push_edge(None, target, EdgeKind::ExposesRoute, line);
            }
        }
    }
}

pub(super) fn emit_route_handler_call(
    handler: Node<'_>,
    group_controller: Option<&str>,
    line: u32,
    state: &mut ExtractState<'_>,
) {
    match handler.kind() {
        "array_creation_expression" => {
            let elems = collect_array_values(handler);
            if let Some(cls) = elems.first().and_then(|e| extract_class_const(*e, state)) {
                if let Some(act) = elems.get(1).and_then(|e| extract_php_string(*e, state)) {
                    state.push_edge(None, format!("{cls}::{act}"), EdgeKind::Calls, line);
                } else {
                    state.push_edge(None, cls, EdgeKind::Calls, line);
                }
            }
        }
        "class_constant_access_expression" => {
            if let Some(cls) = extract_class_const(handler, state) {
                state.push_edge(None, format!("{cls}::__invoke"), EdgeKind::Calls, line);
            }
        }
        "string" | "encapsed_string" => {
            if let Some(raw) = extract_php_string(handler, state) {
                if let Some((cls, act)) = raw.split_once('@') {
                    let cls_clean = clean_php_name(cls);
                    state.push_edge(None, format!("{cls_clean}::{act}"), EdgeKind::Calls, line);
                } else if let Some(ctrl) = group_controller {
                    state.push_edge(None, format!("{ctrl}::{raw}"), EdgeKind::Calls, line);
                }
            }
        }
        _ => {}
    }
}

pub(super) fn collect_route_context(
    node: Node<'_>,
    state: &ExtractState<'_>,
) -> (String, Option<String>) {
    let mut prefixes: Vec<String> = Vec::new();
    let mut controller: Option<String> = None;

    if is_laravel_api_route_file(state.file) {
        prefixes.push("api".to_owned());
    }

    let mut group_prefixes: Vec<String> = Vec::new();
    let mut cur = node.parent();
    while let Some(parent) = cur {
        if parent.kind() == "member_call_expression"
            && let Some(m) = parent.child_by_field_name("name")
            && state.node_text(m).trim() == "group"
        {
            let (p, c) = extract_chain_prefix_and_controller(parent, state);
            if let Some(pref) = p {
                group_prefixes.push(pref);
            }
            if controller.is_none() {
                controller = c;
            }
        } else if parent.kind() == "scoped_call_expression"
            && let Some(m) = parent.child_by_field_name("name")
            && state.node_text(m).trim() == "group"
            && let Some(args) = parent.child_by_field_name("arguments")
            && let Some(first) = collect_argument_exprs(args).into_iter().next()
            && let Some(pref) = extract_array_key_string(first, "prefix", state)
        {
            group_prefixes.push(pref);
        }
        cur = parent.parent();
    }
    group_prefixes.reverse();
    prefixes.extend(group_prefixes);

    if node.kind() == "member_call_expression" {
        let (p, c) = extract_chain_prefix_and_controller(node, state);
        if let Some(pref) = p {
            prefixes.push(pref);
        }
        if controller.is_none() {
            controller = c;
        }
    }

    let mut combined = String::new();
    for seg in prefixes {
        combined = join_route_paths(&combined, &seg);
    }
    (combined, controller)
}

pub(super) fn extract_chain_prefix_and_controller(
    call_node: Node<'_>,
    state: &ExtractState<'_>,
) -> (Option<String>, Option<String>) {
    let mut prefixes = Vec::new();
    let mut controller = None;
    let mut cur = call_node.child_by_field_name("object");
    while let Some(obj) = cur {
        match obj.kind() {
            "scoped_call_expression" | "member_call_expression" => {
                if let Some(name_node) = obj.child_by_field_name("name") {
                    let m = state.node_text(name_node).trim();
                    let args = obj.child_by_field_name("arguments");
                    if m == "prefix"
                        && let Some(a) =
                            args.and_then(|al| collect_argument_exprs(al).into_iter().next())
                        && let Some(s) = extract_php_string(a, state)
                    {
                        prefixes.push(s);
                    } else if m == "controller"
                        && controller.is_none()
                        && let Some(a) =
                            args.and_then(|al| collect_argument_exprs(al).into_iter().next())
                    {
                        controller = extract_class_const(a, state);
                    }
                }
                cur = obj.child_by_field_name("object");
            }
            _ => break,
        }
    }
    prefixes.reverse();
    let joined = if prefixes.is_empty() {
        None
    } else {
        let mut acc = String::new();
        for p in prefixes {
            acc = join_route_paths(&acc, &p);
        }
        Some(acc)
    };
    (joined, controller)
}

pub(super) fn is_laravel_api_route_file(file: &str) -> bool {
    let lower = file.replace('\\', "/").to_ascii_lowercase();
    lower == "routes/api.php"
        || lower.ends_with("/routes/api.php")
        || lower.starts_with("routes/api/")
        || lower.contains("/routes/api/")
}
