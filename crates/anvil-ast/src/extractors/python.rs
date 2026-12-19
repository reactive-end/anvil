//! AST symbol and edge extractor for Python.

use anvil_core::traits::{EdgeKind, SymbolKind};
use tree_sitter::Node;

use super::ExtractState;
use super::http_route::normalize_route_target;
use super::python_types;

/// Visits a single Python AST node to extract symbols, imports, inheritance, and calls.
pub fn visit_node(node: Node<'_>, state: &mut ExtractState<'_>) {
    match node.kind() {
        "import_statement" => extract_import(node, state),
        "import_from_statement" => extract_import_from(node, state),
        "function_definition" => extract_function(node, state),
        "class_definition" => extract_class(node, state),
        "call" => extract_call(node, state),
        _ => {}
    }
}

fn enclosing_class(node: Node<'_>, state: &ExtractState<'_>) -> Option<String> {
    python_types::enclosing_class_name(node, state)
}

fn extract_import(node: Node<'_>, state: &mut ExtractState<'_>) {
    let line = ExtractState::line_of(node);
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        let target = match child.kind() {
            "dotted_name" => state.node_text(child).trim().to_owned(),
            "aliased_import" => child
                .child_by_field_name("name")
                .map(|n| state.node_text(n).trim().to_owned())
                .unwrap_or_default(),
            _ => continue,
        };
        state.push_edge(None, target, EdgeKind::Imports, line);
    }
}

fn extract_import_from(node: Node<'_>, state: &mut ExtractState<'_>) {
    let line = ExtractState::line_of(node);
    let Some(mod_node) = node.child_by_field_name("module_name") else {
        return;
    };
    let target = state.node_text(mod_node).trim().to_owned();
    // `from . import x` names no module: each imported name may be a submodule of the package.
    if !target.is_empty() && target.bytes().all(|b| b == b'.') {
        let mut cursor = node.walk();
        let names: Vec<String> = node
            .children_by_field_name("name", &mut cursor)
            .filter_map(|name| imported_name(name, state))
            .collect();
        if !names.is_empty() {
            for name in names {
                state.push_edge(None, format!("{target}{name}"), EdgeKind::Imports, line);
            }
            return;
        }
    }
    state.push_edge(None, target, EdgeKind::Imports, line);
}

/// `x` of `import x` / `import x as y` inside a `from ... import` statement.
fn imported_name(node: Node<'_>, state: &ExtractState<'_>) -> Option<String> {
    let name = match node.kind() {
        "dotted_name" => node,
        "aliased_import" => node.child_by_field_name("name")?,
        _ => return None,
    };
    Some(state.node_text(name).trim().to_owned())
}

fn extract_function(node: Node<'_>, state: &mut ExtractState<'_>) {
    let Some(name_node) = node.child_by_field_name("name") else {
        return;
    };
    let name = state.node_text(name_node).to_owned();
    let exported = !name.starts_with('_');
    let span = ExtractState::span_of(node);
    let (kind, qualified) = match enclosing_class(node, state) {
        Some(cls) => (SymbolKind::Method, format!("{cls}.{name}")),
        None => (SymbolKind::Function, name.clone()),
    };
    extract_route_decorators(node, &qualified, state);
    let signature = function_signature(node, &name, state);
    state.push_symbol(name, qualified, kind, span, Some(signature), exported);
}

/// `def name(params) -> Type`, with the return type inferred from `return Foo(...)` when the
/// function states none, so calls on what it returns can be resolved.
fn function_signature(node: Node<'_>, name: &str, state: &ExtractState<'_>) -> String {
    let params = node
        .child_by_field_name("parameters")
        .map(|p| state.node_text(p).split_whitespace().collect::<Vec<_>>().join(" "))
        .unwrap_or_else(|| "()".to_owned());
    let params = if params.chars().count() > 160 {
        format!("{}...)", params.chars().take(156).collect::<String>())
    } else {
        params
    };
    match python_types::return_type(node, state) {
        Some(ret) => format!("def {name}{params} -> {ret}"),
        None => format!("def {name}{params}"),
    }
}

fn extract_route_decorators(fn_node: Node<'_>, qualified_fn: &str, state: &mut ExtractState<'_>) {
    let Some(parent) = fn_node.parent() else {
        return;
    };
    if parent.kind() != "decorated_definition" {
        return;
    }
    let mut cursor = parent.walk();
    for child in parent.named_children(&mut cursor) {
        if child.kind() != "decorator" {
            continue;
        }
        emit_python_decorator_route(child, qualified_fn, state);
    }
}

fn emit_python_decorator_route(dec: Node<'_>, qualified_fn: &str, state: &mut ExtractState<'_>) {
    let Some(call) = dec.named_child(0) else {
        return;
    };
    if call.kind() != "call" {
        return;
    }
    let Some(fn_expr) = call.child_by_field_name("function") else {
        return;
    };
    if fn_expr.kind() != "attribute" {
        return;
    }
    let Some(attr) = fn_expr.child_by_field_name("attribute") else {
        return;
    };
    let attr_name = state.node_text(attr).trim();
    let Some(args) = call.child_by_field_name("arguments") else {
        return;
    };
    let Some(path) = extract_python_route_path(args, state) else {
        return;
    };
    if !path.starts_with('/') {
        return;
    }

    let methods: Vec<String> = match attr_name {
        "get" | "post" | "put" | "patch" | "delete" | "head" | "options" => {
            vec![attr_name.to_owned()]
        }
        "route" | "api_route" => {
            let list = extract_python_methods_kwarg(args, state);
            if !list.is_empty() {
                list
            } else if attr_name == "api_route" {
                vec!["ANY".to_owned()]
            } else {
                vec!["GET".to_owned()]
            }
        }
        _ => return,
    };

    let line = ExtractState::line_of(dec);
    for method in methods {
        if let Some(target) = normalize_route_target(&method, &path) {
            state.push_edge(Some(qualified_fn.to_owned()), target, EdgeKind::ExposesRoute, line);
        }
    }
}

fn extract_python_route_path(args: Node<'_>, state: &ExtractState<'_>) -> Option<String> {
    let mut cursor = args.walk();
    for arg in args.named_children(&mut cursor) {
        if arg.kind() == "string" {
            return Some(unquote_python_string(state.node_text(arg)));
        }
        if arg.kind() == "keyword_argument"
            && let Some(k) = arg.child_by_field_name("name")
            && matches!(state.node_text(k).trim(), "path" | "rule")
            && let Some(v) = arg.child_by_field_name("value")
            && v.kind() == "string"
        {
            return Some(unquote_python_string(state.node_text(v)));
        }
    }
    None
}

fn extract_python_methods_kwarg(args: Node<'_>, state: &ExtractState<'_>) -> Vec<String> {
    let mut out = Vec::new();
    let mut cursor = args.walk();
    for arg in args.named_children(&mut cursor) {
        if arg.kind() != "keyword_argument" {
            continue;
        }
        let Some(k) = arg.child_by_field_name("name") else {
            continue;
        };
        if state.node_text(k).trim() != "methods" {
            continue;
        }
        let Some(v) = arg.child_by_field_name("value") else {
            continue;
        };
        if !matches!(v.kind(), "list" | "tuple" | "set") {
            continue;
        }
        let mut inner = v.walk();
        for item in v.named_children(&mut inner) {
            if item.kind() == "string" {
                let m = unquote_python_string(state.node_text(item));
                if !m.is_empty() {
                    out.push(m);
                }
            }
        }
    }
    out
}

fn unquote_python_string(raw: &str) -> String {
    let stripped = raw.trim().trim_start_matches(['f', 'F', 'r', 'R', 'u', 'U', 'b', 'B']);
    ExtractState::unquote(stripped).trim().to_owned()
}

fn extract_class(node: Node<'_>, state: &mut ExtractState<'_>) {
    let Some(name_node) = node.child_by_field_name("name") else {
        return;
    };
    let class_name = state.node_text(name_node).to_owned();
    let exported = !class_name.starts_with('_');
    let span = ExtractState::span_of(node);
    let line = span.0;
    let bases = python_types::class_bases(node, state);
    let signature = if bases.is_empty() {
        format!("class {class_name}")
    } else {
        format!("class {class_name}({})", bases.join(", "))
    };
    state.push_symbol(
        class_name.clone(),
        class_name.clone(),
        SymbolKind::Class,
        span,
        Some(signature),
        exported,
    );
    for attr in python_types::class_attributes(node, state) {
        let exported = !attr.name.starts_with('_');
        state.push_symbol(
            attr.name.clone(),
            format!("{class_name}.{}", attr.name),
            SymbolKind::Variable,
            attr.span,
            Some(format!("{}: {}", attr.name, attr.type_spec)),
            exported,
        );
    }

    if let Some(supers) = node.child_by_field_name("superclasses") {
        let mut cursor = supers.walk();
        for arg in supers.named_children(&mut cursor) {
            if matches!(arg.kind(), "identifier" | "attribute") {
                let target = state.node_text(arg).trim().to_owned();
                state.push_edge(Some(class_name.clone()), target, EdgeKind::Extends, line);
            }
        }
    }
}

fn extract_call(node: Node<'_>, state: &mut ExtractState<'_>) {
    let Some(fn_node) = node.child_by_field_name("function") else {
        return;
    };
    let callee = state.node_text(fn_node).trim().to_owned();
    let caller = python_types::enclosing_function(node, state).map(|(_, qualified)| qualified);
    let line = ExtractState::line_of(node);
    let mut http_edges = Vec::new();
    super::python_http::extract_http_call(node, &callee, caller.as_deref(), state, &mut http_edges);
    let target = python_types::typed_callee(&callee, node, state).unwrap_or(callee);
    for (src, tgt, kind, edge_line) in http_edges {
        state.push_edge(src, tgt, kind, edge_line);
    }
    state.push_edge(caller.clone(), target, EdgeKind::Calls, line);
    extract_callback_arguments(node, caller, line, state);
}

/// Functions and methods handed over as arguments (`run_in_executor(pool, self.stt.transcribe)`,
/// `Thread(target=worker)`): the callee runs them, so the caller depends on them. Emitted as
/// `ref:<target>`, which resolves only to a function or method.
fn extract_callback_arguments(
    call: Node<'_>,
    caller: Option<String>,
    line: u32,
    state: &mut ExtractState<'_>,
) {
    let Some(args) = call.child_by_field_name("arguments") else {
        return;
    };
    let mut cursor = args.walk();
    let values: Vec<Node<'_>> = args
        .named_children(&mut cursor)
        .map(|arg| match arg.kind() {
            "keyword_argument" => arg.child_by_field_name("value").unwrap_or(arg),
            _ => arg,
        })
        .filter(|arg| matches!(arg.kind(), "identifier" | "attribute"))
        .collect();
    for value in values {
        let text = state.node_text(value).trim().to_owned();
        let target = match value.kind() {
            "attribute" => match python_types::typed_callee(&text, call, state) {
                Some(typed) => typed,
                None => continue,
            },
            _ => text,
        };
        state.push_edge(caller.clone(), format!("ref:{target}"), EdgeKind::Calls, line);
    }
}
