//! Local receiver-type lookup for Kotlin dotted calls (`repo.cancel()`, `this.transition()`).

use tree_sitter::Node;

use crate::extractors::ExtractState;

/// Rewrites a dotted Kotlin `callee` to `TypeName.member` when the receiver's type can be read
/// from the enclosing function parameters, constructor parameters, class properties, or local
/// `val`/`var` declarations. Unknown lowercase receivers stay unchanged.
pub fn typed_callee(call_node: Node<'_>, callee: &str, state: &ExtractState<'_>) -> String {
    let cleaned = callee.replace("?.", ".");
    let Some((recv, member)) = cleaned.rsplit_once('.') else {
        return callee.to_owned();
    };
    let recv = recv.trim();
    let member = member.trim();
    if member.is_empty() || member.contains(['(', '{', '\n']) {
        return callee.to_owned();
    }
    let parts: Vec<&str> = recv.split('.').map(str::trim).collect();
    match parts.as_slice() {
        ["this"] => match super::kotlin::enclosing_class(call_node, state) {
            Some(cls) => format!("{cls}.{member}"),
            None => cleaned,
        },
        ["this", prop] => match class_member_type(call_node, prop, state) {
            Some(ty) => format!("{ty}.{member}"),
            None => cleaned,
        },
        [ident] if starts_lowercase(ident) => match receiver_type(call_node, ident, state) {
            Some(ty) => format!("{ty}.{member}"),
            None => cleaned,
        },
        _ => cleaned,
    }
}

fn starts_lowercase(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_lowercase() || c == '_')
}

fn receiver_type(node: Node<'_>, ident: &str, state: &ExtractState<'_>) -> Option<String> {
    let mut cur = node.parent();
    while let Some(parent) = cur {
        match parent.kind() {
            "function_declaration" => {
                if let Some(ty) = fn_param_type(parent, ident, state) {
                    return Some(ty);
                }
            }
            "class_declaration" | "object_declaration" => {
                if let Some(ty) = class_member_type(node, ident, state) {
                    return Some(ty);
                }
            }
            "statements" | "function_body" => {
                if let Some(ty) = local_property_type(parent, ident, node.start_byte(), state) {
                    return Some(ty);
                }
            }
            _ => {}
        }
        cur = parent.parent();
    }
    None
}

fn fn_param_type(fn_node: Node<'_>, ident: &str, state: &ExtractState<'_>) -> Option<String> {
    let mut cursor = fn_node.walk();
    for child in fn_node.named_children(&mut cursor) {
        if child.kind() != "function_value_parameters" {
            continue;
        }
        let mut p_cursor = child.walk();
        for param in child.named_children(&mut p_cursor) {
            if param.kind() == "parameter"
                && param.named_child(0).is_some_and(|n| state.node_text(n).trim() == ident)
                && let Some(ty) = first_type_node(param, state)
            {
                return Some(ty);
            }
        }
    }
    None
}

fn class_member_type(node: Node<'_>, ident: &str, state: &ExtractState<'_>) -> Option<String> {
    let mut cur = node.parent();
    while let Some(parent) = cur {
        if !matches!(parent.kind(), "class_declaration" | "object_declaration") {
            cur = parent.parent();
            continue;
        }
        let mut cursor = parent.walk();
        for child in parent.named_children(&mut cursor) {
            if child.kind() == "primary_constructor"
                && let Some(ty) = ctor_param_type(child, ident, state)
            {
                return Some(ty);
            }
            if child.kind() == "class_body"
                && let Some(ty) = body_property_type(child, ident, state)
            {
                return Some(ty);
            }
        }
        return None;
    }
    None
}

fn ctor_param_type(ctor: Node<'_>, ident: &str, state: &ExtractState<'_>) -> Option<String> {
    let mut cursor = ctor.walk();
    for child in ctor.named_children(&mut cursor) {
        if child.kind() != "class_parameter" {
            continue;
        }
        let mut c_cursor = child.walk();
        let has_name = child
            .named_children(&mut c_cursor)
            .any(|n| n.kind() == "simple_identifier" && state.node_text(n).trim() == ident);
        if has_name && let Some(ty) = first_type_node(child, state) {
            return Some(ty);
        }
    }
    None
}

fn body_property_type(body: Node<'_>, ident: &str, state: &ExtractState<'_>) -> Option<String> {
    let mut cursor = body.walk();
    for child in body.named_children(&mut cursor) {
        if child.kind() == "property_declaration"
            && let Some(ty) = property_decl_type(child, ident, state)
        {
            return Some(ty);
        }
    }
    None
}

fn local_property_type(
    block: Node<'_>,
    ident: &str,
    before_byte: usize,
    state: &ExtractState<'_>,
) -> Option<String> {
    let mut cursor = block.walk();
    for child in block.named_children(&mut cursor) {
        if child.start_byte() >= before_byte {
            break;
        }
        if child.kind() == "property_declaration"
            && let Some(ty) = property_decl_type(child, ident, state)
        {
            return Some(ty);
        }
    }
    None
}

fn property_decl_type(prop: Node<'_>, ident: &str, state: &ExtractState<'_>) -> Option<String> {
    let mut cursor = prop.walk();
    let var_decl = prop.named_children(&mut cursor).find(|n| n.kind() == "variable_declaration")?;
    let name_ok = var_decl
        .named_children(&mut var_decl.walk())
        .any(|n| n.kind() == "simple_identifier" && state.node_text(n).trim() == ident);
    if !name_ok {
        return None;
    }
    first_type_node(var_decl, state).or_else(|| {
        let mut p_cursor = prop.walk();
        for child in prop.named_children(&mut p_cursor) {
            if child.kind() == "call_expression"
                && let Some(target) = child.named_child(0)
            {
                return clean_type_name(state.node_text(target));
            }
        }
        None
    })
}

fn first_type_node(node: Node<'_>, state: &ExtractState<'_>) -> Option<String> {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if matches!(child.kind(), "user_type" | "nullable_type") {
            return clean_type_name(state.node_text(child));
        }
    }
    None
}

fn clean_type_name(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_end_matches('?').trim();
    let before_gen = trimmed.split('<').next().unwrap_or(trimmed).trim();
    let last = before_gen.rsplit('.').next().unwrap_or(before_gen).trim();
    (!last.is_empty()
        && last.starts_with(|c: char| c.is_ascii_uppercase())
        && last.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
    .then(|| last.to_owned())
}
