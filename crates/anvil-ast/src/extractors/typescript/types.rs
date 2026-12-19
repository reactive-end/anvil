//! Local receiver-type lookup for TypeScript/JavaScript dotted calls.

use tree_sitter::Node;

use crate::extractors::ExtractState;

/// Rewrites a dotted `callee` to `TypeName.method` when the receiver's type or namespace import
/// can be read from the enclosing scope. Unknown lowercase receivers stay unchanged so the
/// resolver never guesses a target by bare method name.
pub fn typed_callee(call_node: Node<'_>, callee: &str, state: &ExtractState<'_>) -> String {
    if !callee.contains('.') {
        return callee.to_owned();
    }
    let parts: Vec<&str> = callee.split('.').collect();
    match parts.as_slice() {
        ["this", method] => match enclosing_class_name(call_node, state) {
            Some(cls) => format!("{cls}.{method}"),
            None => callee.to_owned(),
        },
        ["this", prop, method] => match class_field_type(call_node, prop, state) {
            Some(ty) => format!("{ty}.{method}"),
            None => callee.to_owned(),
        },
        [ident, method] if starts_lowercase(ident) => {
            if let Some(ty) = local_var_type(call_node, ident, state) {
                format!("{ty}.{method}")
            } else if is_namespace_import(call_node, ident, state) {
                (*method).to_owned()
            } else {
                callee.to_owned()
            }
        }
        _ => callee.to_owned(),
    }
}

fn starts_lowercase(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_lowercase() || c == '_' || c == '$')
}

fn enclosing_class_node(node: Node<'_>) -> Option<Node<'_>> {
    let mut cur = node.parent();
    while let Some(parent) = cur {
        if super::is_class(parent.kind()) {
            return Some(parent);
        }
        cur = parent.parent();
    }
    None
}

fn enclosing_class_name(node: Node<'_>, state: &ExtractState<'_>) -> Option<String> {
    enclosing_class_node(node)?
        .child_by_field_name("name")
        .map(|n| state.node_text(n).trim().to_owned())
}

fn class_field_type(node: Node<'_>, prop: &str, state: &ExtractState<'_>) -> Option<String> {
    let cls = enclosing_class_node(node)?;
    let body = cls.child_by_field_name("body")?;
    let mut cursor = body.walk();
    for member in body.named_children(&mut cursor) {
        if matches!(member.kind(), "public_field_definition" | "field_definition")
            && member.child_by_field_name("name").is_some_and(|n| state.node_text(n).trim() == prop)
            && let Some(ty) = field_or_var_type(member, state)
        {
            return Some(ty);
        }
        if member.kind() == "method_definition"
            && member
                .child_by_field_name("name")
                .is_some_and(|n| state.node_text(n).trim() == "constructor")
            && let Some(ty) = param_list_type(member, prop, state)
        {
            return Some(ty);
        }
    }
    None
}

fn local_var_type(node: Node<'_>, ident: &str, state: &ExtractState<'_>) -> Option<String> {
    let mut cur = node.parent();
    while let Some(parent) = cur {
        if let Some(ty) = param_list_type(parent, ident, state) {
            return Some(ty);
        }
        if matches!(parent.kind(), "statement_block" | "program")
            && let Some(ty) = block_var_type(parent, ident, node.start_byte(), state)
        {
            return Some(ty);
        }
        cur = parent.parent();
    }
    None
}

fn param_list_type(node: Node<'_>, ident: &str, state: &ExtractState<'_>) -> Option<String> {
    if node.kind() == "arrow_function"
        && let Some(param) = node.child_by_field_name("parameter")
        && state.node_text(param).trim() == ident
    {
        return None;
    }
    let params = node.child_by_field_name("parameters")?;
    let mut cursor = params.walk();
    for param in params.named_children(&mut cursor) {
        if !matches!(param.kind(), "required_parameter" | "optional_parameter") {
            continue;
        }
        let name_node = param.child_by_field_name("pattern").or_else(|| param.named_child(0));
        if name_node.is_some_and(|n| state.node_text(n).trim() == ident)
            && let Some(ty) = annotation_type(param, state)
        {
            return Some(ty);
        }
    }
    None
}

fn block_var_type(
    block: Node<'_>,
    ident: &str,
    before_byte: usize,
    state: &ExtractState<'_>,
) -> Option<String> {
    let mut cursor = block.walk();
    for stmt in block.named_children(&mut cursor) {
        if stmt.start_byte() >= before_byte {
            break;
        }
        let decl = if stmt.kind() == "export_statement" {
            stmt.child_by_field_name("declaration").unwrap_or(stmt)
        } else {
            stmt
        };
        if !matches!(decl.kind(), "lexical_declaration" | "variable_declaration") {
            continue;
        }
        let mut d_cursor = decl.walk();
        for item in decl.named_children(&mut d_cursor) {
            if item.kind() == "variable_declarator"
                && item
                    .child_by_field_name("name")
                    .is_some_and(|n| state.node_text(n).trim() == ident)
                && let Some(ty) = field_or_var_type(item, state)
            {
                return Some(ty);
            }
        }
    }
    None
}

fn field_or_var_type(node: Node<'_>, state: &ExtractState<'_>) -> Option<String> {
    annotation_type(node, state).or_else(|| {
        let value = node.child_by_field_name("value")?;
        if value.kind() == "new_expression" {
            let ctor = value.child_by_field_name("constructor")?;
            return extract_type_name(state.node_text(ctor));
        }
        None
    })
}

fn annotation_type(node: Node<'_>, state: &ExtractState<'_>) -> Option<String> {
    let type_ann = node.child_by_field_name("type")?;
    extract_type_name(state.node_text(type_ann))
}

fn extract_type_name(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_start_matches(':').trim();
    for part in trimmed.split(['|', '&']) {
        let seg = part.trim().trim_start_matches("readonly ").trim();
        let base = seg.split('<').next().unwrap_or(seg).trim().trim_end_matches(['?', ';', ')']);
        let base = base.trim_end_matches("[]").trim();
        if matches!(base, "null" | "undefined" | "void" | "never" | "unknown" | "any") {
            continue;
        }
        if !base.is_empty()
            && base.starts_with(|c: char| c.is_ascii_uppercase())
            && base.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
        {
            return Some(base.to_owned());
        }
    }
    None
}

fn is_namespace_import(node: Node<'_>, ident: &str, state: &ExtractState<'_>) -> bool {
    let mut cur = node.parent();
    let mut program = None;
    while let Some(parent) = cur {
        if parent.kind() == "program" {
            program = Some(parent);
            break;
        }
        cur = parent.parent();
    }
    let Some(program) = program else {
        return false;
    };
    let mut cursor = program.walk();
    for stmt in program.named_children(&mut cursor) {
        if stmt.kind() != "import_statement" {
            continue;
        }
        let mut s_cursor = stmt.walk();
        for child in stmt.named_children(&mut s_cursor) {
            if child.kind() != "import_clause" {
                continue;
            }
            let mut c_cursor = child.walk();
            if child.named_children(&mut c_cursor).any(|item| {
                item.kind() == "namespace_import"
                    && item
                        .named_children(&mut item.walk())
                        .any(|n| n.kind() == "identifier" && state.node_text(n).trim() == ident)
            }) {
                return true;
            }
        }
    }
    false
}
