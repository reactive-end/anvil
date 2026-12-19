//! AST symbol and edge extractor for TypeScript, TSX, JavaScript, and JSX.

mod calls;
mod frameworks;
mod http_calls;
mod nest_routes;
mod types;

use anvil_core::traits::{EdgeKind, Language, SymbolKind};
use tree_sitter::Node;

use super::ExtractState;

/// Visits a single AST node for TS/TSX/JS/JSX symbol and edge extraction.
pub fn visit_node(node: Node<'_>, state: &mut ExtractState<'_>) {
    match node.kind() {
        "import_statement" => extract_import(node, state),
        "export_statement" => extract_reexport(node, state),
        "function_declaration" | "generator_function_declaration" => extract_function(node, state),
        "interface_declaration" => extract_interface(node, state),
        "type_alias_declaration" => extract_type_alias(node, state),
        kind if is_class(kind) => extract_class(node, state),
        "method_definition" => extract_method(node, state),
        "method_signature" | "abstract_method_signature" => extract_member_signature(node, state),
        "variable_declarator" => extract_variable(node, state),
        "call_expression" => extract_call(node, state),
        "new_expression" => extract_new(node, state),
        "jsx_opening_element" | "jsx_self_closing_element" => extract_jsx(node, state),
        _ => {}
    }
}

/// A class declaration node; `abstract class` has a node kind of its own in the TypeScript grammar.
fn is_class(kind: &str) -> bool {
    matches!(kind, "class_declaration" | "abstract_class_declaration")
}

fn is_exported(node: Node<'_>) -> bool {
    node.parent().is_some_and(|p| p.kind() == "export_statement")
}

fn enclosing_class_node(node: Node<'_>) -> Option<Node<'_>> {
    let mut cur = node.parent();
    while let Some(parent) = cur {
        if is_class(parent.kind()) {
            return Some(parent);
        }
        cur = parent.parent();
    }
    None
}

fn extract_import(node: Node<'_>, state: &mut ExtractState<'_>) {
    if let Some(source_node) = node.child_by_field_name("source") {
        let target = ExtractState::unquote(state.node_text(source_node)).to_owned();
        state.push_edge(None, target, EdgeKind::Imports, ExtractState::line_of(node));
    }
}

fn extract_reexport(node: Node<'_>, state: &mut ExtractState<'_>) {
    if let Some(source_node) = node.child_by_field_name("source") {
        let target = ExtractState::unquote(state.node_text(source_node)).to_owned();
        state.push_edge(None, target, EdgeKind::ReExports, ExtractState::line_of(node));
        return;
    }
    // `import { apiUrl } from './base'; export { apiUrl };` re-exports `./base` as surely as
    // `export { apiUrl } from './base'` does.
    let mut cursor = node.walk();
    let Some(clause) = node.named_children(&mut cursor).find(|c| c.kind() == "export_clause")
    else {
        return;
    };
    let mut names_cursor = clause.walk();
    let names: Vec<String> = clause
        .named_children(&mut names_cursor)
        .filter(|spec| spec.kind() == "export_specifier")
        .filter_map(|spec| spec.child_by_field_name("name"))
        .map(|name| state.node_text(name).trim().to_owned())
        .collect();
    let Some(program) = node.parent().filter(|p| p.kind() == "program") else {
        return;
    };
    let mut stmts = program.walk();
    let mut sources: Vec<String> = Vec::new();
    for stmt in program.named_children(&mut stmts) {
        if stmt.kind() == "import_statement"
            && let Some(source_node) = stmt.child_by_field_name("source")
            && import_binds_any(stmt, &names, state)
        {
            let source = ExtractState::unquote(state.node_text(source_node)).to_owned();
            if !sources.contains(&source) {
                sources.push(source);
            }
        }
    }
    for source in sources {
        state.push_edge(None, source, EdgeKind::ReExports, ExtractState::line_of(node));
    }
}

/// Whether `import_stmt` binds one of `names` locally (default, namespace, or named import,
/// under its alias when it has one).
fn import_binds_any(import_stmt: Node<'_>, names: &[String], state: &ExtractState<'_>) -> bool {
    let mut pending = vec![import_stmt];
    while let Some(node) = pending.pop() {
        let local = match node.kind() {
            "import_specifier" => {
                node.child_by_field_name("alias").or_else(|| node.child_by_field_name("name"))
            }
            "identifier"
                if node
                    .parent()
                    .is_some_and(|p| matches!(p.kind(), "import_clause" | "namespace_import")) =>
            {
                Some(node)
            }
            _ => None,
        };
        if let Some(local) = local {
            if names.iter().any(|n| n == state.node_text(local).trim()) {
                return true;
            }
            continue;
        }
        let mut cursor = node.walk();
        pending.extend(node.named_children(&mut cursor));
    }
    false
}

fn extract_function(node: Node<'_>, state: &mut ExtractState<'_>) {
    let Some(name_node) = node.child_by_field_name("name") else {
        return;
    };
    let name = state.node_text(name_node).to_owned();
    let is_tsx = matches!(state.language, Language::Tsx | Language::Jsx);
    let kind = if is_tsx && name.starts_with(char::is_uppercase) {
        SymbolKind::Component
    } else {
        SymbolKind::Function
    };
    state.push_symbol(
        name.clone(),
        name,
        kind,
        ExtractState::span_of(node),
        None,
        is_exported(node),
    );
}

fn extract_interface(node: Node<'_>, state: &mut ExtractState<'_>) {
    let Some(name_node) = node.child_by_field_name("name") else {
        return;
    };
    let name = state.node_text(name_node).to_owned();
    let span = ExtractState::span_of(node);
    state.push_symbol(
        name.clone(),
        name.clone(),
        SymbolKind::Interface,
        span,
        None,
        is_exported(node),
    );

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "extends_type_clause" {
            let mut inner = child.walk();
            for item in child.named_children(&mut inner) {
                let target = state.node_text(item).trim().to_owned();
                state.push_edge(Some(name.clone()), target, EdgeKind::Extends, span.0);
            }
        }
    }
}

fn extract_type_alias(node: Node<'_>, state: &mut ExtractState<'_>) {
    let Some(name_node) = node.child_by_field_name("name") else {
        return;
    };
    let name = state.node_text(name_node).to_owned();
    state.push_symbol(
        name.clone(),
        name,
        SymbolKind::TypeAlias,
        ExtractState::span_of(node),
        None,
        is_exported(node),
    );
}

fn extract_class(node: Node<'_>, state: &mut ExtractState<'_>) {
    let Some(name_node) = node.child_by_field_name("name") else {
        return;
    };
    let class_name = state.node_text(name_node).to_owned();
    let span = ExtractState::span_of(node);
    let decorators = frameworks::collect_decorators(node);
    let (kind, signature) =
        frameworks::classify_class_decorators(&class_name, &decorators, span, state);
    state.push_symbol(
        class_name.clone(),
        class_name.clone(),
        kind,
        span,
        signature,
        is_exported(node),
    );
    frameworks::extract_class_heritage(node, &class_name, span.0, state);
    frameworks::extract_decorator_refs(&decorators, &class_name, span.0, state);
    nest_routes::extract_ws_gateway(&class_name, &decorators, span.0, state);
}

fn extract_method(node: Node<'_>, state: &mut ExtractState<'_>) {
    let Some(name_node) = node.child_by_field_name("name") else {
        return;
    };
    let method_name = state.node_text(name_node).to_owned();
    let class_node = enclosing_class_node(node);
    let class_name = class_node
        .and_then(|c| c.child_by_field_name("name"))
        .map(|n| state.node_text(n).to_owned());
    let span = ExtractState::span_of(node);

    if method_name == "constructor" {
        frameworks::extract_di_params(node, class_name.as_deref(), span.0, state);
        if let Some(cls) = &class_name {
            let qualified = format!("{cls}.constructor");
            state.push_symbol(method_name, qualified, SymbolKind::Method, span, None, false);
        }
        return;
    }

    let qualified = match class_name {
        Some(cls) => format!("{cls}.{method_name}"),
        None => method_name.clone(),
    };
    nest_routes::extract_method_routes(node, class_node, &qualified, state);
    let mut method_decs = Vec::new();
    let mut sib = node.prev_named_sibling();
    while let Some(s) = sib {
        if s.kind() != "decorator" {
            break;
        }
        method_decs.push(s);
        sib = s.prev_named_sibling();
    }
    frameworks::extract_decorator_refs(&method_decs, &qualified, span.0, state);
    state.push_symbol(method_name, qualified, SymbolKind::Method, span, None, false);
}

/// A method an interface declares (`find(id: string): Promise<User>;`) or an abstract class
/// leaves to its subclasses: a `Contract.method` symbol, so a call made through a field typed
/// with the contract resolves to it. Overload signatures of a class are skipped: the class's
/// own `method_definition` is the symbol.
fn extract_member_signature(node: Node<'_>, state: &mut ExtractState<'_>) {
    let Some(name_node) = node.child_by_field_name("name") else {
        return;
    };
    let owner = if node.kind() == "abstract_method_signature" {
        enclosing_class_node(node)
    } else {
        node.parent()
            .filter(|body| matches!(body.kind(), "interface_body" | "object_type"))
            .and_then(|body| body.parent())
            .filter(|decl| decl.kind() == "interface_declaration")
    };
    let Some(owner_name) = owner.and_then(|o| o.child_by_field_name("name")) else {
        return;
    };
    let method_name = state.node_text(name_node).to_owned();
    let qualified = format!("{}.{method_name}", state.node_text(owner_name));
    state.push_symbol(
        method_name,
        qualified,
        SymbolKind::Method,
        ExtractState::span_of(node),
        None,
        false,
    );
}

fn extract_variable(node: Node<'_>, state: &mut ExtractState<'_>) {
    let Some(decl) = node.parent() else {
        return;
    };
    if !matches!(decl.kind(), "lexical_declaration" | "variable_declaration") {
        return;
    }
    let Some(parent_stmt) = decl.parent() else {
        return;
    };
    if !matches!(parent_stmt.kind(), "program" | "export_statement") {
        return;
    }
    let Some(name_node) = node.child_by_field_name("name") else {
        return;
    };
    if name_node.kind() != "identifier" {
        return;
    }
    let name = state.node_text(name_node).to_owned();
    let value_kind = node.child_by_field_name("value").map(|v| v.kind());
    let is_fn = matches!(value_kind, Some("arrow_function" | "function_expression"));
    let is_tsx = matches!(state.language, Language::Tsx | Language::Jsx);
    let kind = if is_fn && is_tsx && name.starts_with(char::is_uppercase) {
        SymbolKind::Component
    } else if is_fn {
        SymbolKind::Function
    } else if state.node_text(decl).starts_with("const ") {
        SymbolKind::Constant
    } else {
        SymbolKind::Variable
    };
    state.push_symbol(
        name.clone(),
        name.clone(),
        kind,
        ExtractState::span_of(node),
        None,
        parent_stmt.kind() == "export_statement",
    );
    frameworks::extract_provider_array_var(node, &name, state);
}

fn extract_call(node: Node<'_>, state: &mut ExtractState<'_>) {
    let Some(fn_node) = node.child_by_field_name("function") else {
        return;
    };
    let line = ExtractState::line_of(node);
    if fn_node.kind() == "identifier"
        && state.node_text(fn_node).trim() == "require"
        && let Some(args) = node.child_by_field_name("arguments")
        && let Some(first) = args.named_child(0)
        && first.kind() == "string"
    {
        let target = ExtractState::unquote(state.node_text(first)).to_owned();
        state.push_edge(None, target, EdgeKind::Imports, line);
        return;
    }
    if let Some(callee) = calls::clean_callee(fn_node, state) {
        http_calls::extract_http_call(node, &callee, state);
        nest_routes::extract_global_prefix(node, &callee, state);
        let caller = enclosing_symbol(node, state);
        let target = types::typed_callee(node, &callee, state);
        state.push_edge(caller, target, EdgeKind::Calls, line);
    }
}

/// `new X(...)` calls `X`: the class it builds, so a test that constructs a service by hand uses it.
fn extract_new(node: Node<'_>, state: &mut ExtractState<'_>) {
    let Some(constructor) = node.child_by_field_name("constructor") else {
        return;
    };
    if let Some(class) = calls::clean_callee(constructor, state) {
        http_calls::extract_websocket_new(node, &class, state);
        let caller = enclosing_symbol(node, state);
        state.push_edge(caller, class, EdgeKind::Calls, ExtractState::line_of(node));
    }
}

/// The qualified name of the symbol a call sits in, as its own extraction records it: a method
/// (`Class.method`, `Class.constructor`), a function declaration, or a top-level arrow function
/// constant. `None` for code at module level or in anything without a symbol of its own.
fn enclosing_symbol(node: Node<'_>, state: &ExtractState<'_>) -> Option<String> {
    let mut cur = node.parent();
    while let Some(parent) = cur {
        match parent.kind() {
            "method_definition" => {
                let name = state.node_text(parent.child_by_field_name("name")?).to_owned();
                let class = enclosing_class_node(parent)
                    .and_then(|c| c.child_by_field_name("name"))
                    .map(|n| state.node_text(n).to_owned());
                return Some(match class {
                    Some(cls) => format!("{cls}.{name}"),
                    None => name,
                });
            }
            "function_declaration" | "generator_function_declaration" => {
                return parent.child_by_field_name("name").map(|n| state.node_text(n).to_owned());
            }
            "variable_declarator"
                if parent
                    .parent()
                    .and_then(|decl| decl.parent())
                    .is_some_and(|stmt| matches!(stmt.kind(), "program" | "export_statement"))
                    && parent.child_by_field_name("value").is_some_and(|v| {
                        matches!(
                            v.kind(),
                            "arrow_function" | "function_expression" | "call_expression"
                        )
                    }) =>
            {
                return parent.child_by_field_name("name").map(|n| state.node_text(n).to_owned());
            }
            _ => {}
        }
        cur = parent.parent();
    }
    None
}

fn extract_jsx(node: Node<'_>, state: &mut ExtractState<'_>) {
    let Some(name_node) = node.child_by_field_name("name") else {
        return;
    };
    let tag = state.node_text(name_node).trim().to_owned();
    if !tag.starts_with(char::is_uppercase) {
        return;
    }
    let line = ExtractState::line_of(node);
    let caller = enclosing_symbol(node, state);
    state.push_edge(caller.clone(), tag.clone(), EdgeKind::Calls, line);

    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "jsx_attribute"
            && let Some(prop_node) = child.named_child(0)
        {
            let prop_name = state.node_text(prop_node).trim();
            if !prop_name.is_empty() {
                state.push_edge(
                    caller.clone(),
                    format!("{tag}.{prop_name}"),
                    EdgeKind::UsesProp,
                    ExtractState::line_of(child),
                );
            }
        }
    }
}
