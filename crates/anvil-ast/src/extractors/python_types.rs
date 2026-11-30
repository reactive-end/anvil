//! Static types Python code states or implies, so a call such as `self.llm.stream()` can name the
//! class it lands on (`LLM.stream`) instead of a bare method name any class could own.
//!
//! Types come from annotations (`x: Foo`, `def f(x: Foo) -> Bar`), constructor calls
//! (`x = Foo(...)`), and factory calls (`x = build(...)` becomes `build()`, resolved later through
//! the factory's return type). Anything else stays unknown: an unknown receiver never guesses.

use tree_sitter::Node;

use super::ExtractState;

/// The class definition enclosing `node`.
pub fn enclosing_class(node: Node<'_>) -> Option<Node<'_>> {
    let mut cur = node.parent();
    while let Some(parent) = cur {
        if parent.kind() == "class_definition" {
            return Some(parent);
        }
        cur = parent.parent();
    }
    None
}

/// Name of the class enclosing `node`.
pub fn enclosing_class_name(node: Node<'_>, state: &ExtractState<'_>) -> Option<String> {
    let class = enclosing_class(node)?;
    class.child_by_field_name("name").map(|n| state.node_text(n).to_owned())
}

/// The innermost function enclosing `node`, with the qualified name its symbol is recorded under.
pub fn enclosing_function<'a>(
    node: Node<'a>,
    state: &ExtractState<'_>,
) -> Option<(Node<'a>, String)> {
    let mut cur = node.parent();
    while let Some(parent) = cur {
        if parent.kind() == "function_definition" {
            let name = state.node_text(parent.child_by_field_name("name")?).to_owned();
            let qualified = match enclosing_class_name(parent, state) {
                Some(class) => format!("{class}.{name}"),
                None => name,
            };
            return Some((parent, qualified));
        }
        cur = parent.parent();
    }
    None
}

/// Base class names of `class_node`, last dotted segment each (`abc.ABC` gives `ABC`).
pub fn class_bases(class_node: Node<'_>, state: &ExtractState<'_>) -> Vec<String> {
    let Some(supers) = class_node.child_by_field_name("superclasses") else {
        return Vec::new();
    };
    let mut cursor = supers.walk();
    supers
        .named_children(&mut cursor)
        .filter(|arg| matches!(arg.kind(), "identifier" | "attribute"))
        .map(|arg| last_segment(state.node_text(arg)).to_owned())
        .collect()
}

/// The type an annotation names: `Foo`, `"Foo"`, `Optional[Foo]`, `Foo | None`, `mod.Foo`.
pub fn annotation_type(annotation: Node<'_>, state: &ExtractState<'_>) -> Option<String> {
    let text = state.node_text(annotation).trim().trim_matches(['"', '\'']);
    let inner =
        text.strip_prefix("Optional[").and_then(|rest| rest.strip_suffix(']')).unwrap_or(text);
    let first = inner.split('|').map(str::trim).find(|part| *part != "None")?;
    let base = first.split('[').next().unwrap_or(first).trim();
    let name = last_segment(base);
    is_identifier(name).then(|| name.to_owned())
}

/// The type a value expression produces: `Foo(...)` gives `Foo`, `build(...)` gives `build()`.
pub fn value_type(expr: Node<'_>, state: &ExtractState<'_>) -> Option<String> {
    if expr.kind() != "call" {
        return None;
    }
    let callee = state.node_text(expr.child_by_field_name("function")?).trim();
    if callee.contains(['(', '[']) {
        return None;
    }
    let name = last_segment(callee);
    if !is_identifier(name) {
        return None;
    }
    if name.starts_with(|c: char| c.is_ascii_uppercase()) {
        Some(name.to_owned())
    } else if callee == name && !BUILTIN_CALLS.contains(&name) {
        // Only a plain `factory(...)`: `torch.device(...)` is a library call, not ours.
        Some(format!("{name}()"))
    } else {
        None
    }
}

/// Builtins whose result is never a class of the repository.
const BUILTIN_CALLS: &[&str] = &[
    "next",
    "iter",
    "list",
    "dict",
    "set",
    "tuple",
    "open",
    "len",
    "sorted",
    "reversed",
    "range",
    "enumerate",
    "zip",
    "map",
    "filter",
    "str",
    "int",
    "float",
    "bool",
    "bytes",
    "bytearray",
    "frozenset",
    "getattr",
    "type",
    "super",
    "object",
    "vars",
    "min",
    "max",
    "sum",
    "abs",
    "round",
    "print",
    "input",
    "repr",
    "format",
    "hash",
    "id",
    "isinstance",
    "callable",
    "any",
    "all",
];

/// The type of the local name `name` where `at` uses it: a parameter annotation or an assignment
/// in the enclosing function, else a module-level assignment.
pub fn local_type(name: &str, at: Node<'_>, state: &ExtractState<'_>) -> Option<String> {
    if let Some((func, _)) = enclosing_function(at, state) {
        if let Some(found) = parameter_type(func, name, state) {
            return Some(found);
        }
        if let Some(body) = func.child_by_field_name("body")
            && let Some(found) = assigned_type(body, name, state)
        {
            return Some(found);
        }
    }
    let mut root = at;
    while let Some(parent) = root.parent() {
        root = parent;
    }
    assigned_type(root, name, state)
}

fn parameter_type(func: Node<'_>, name: &str, state: &ExtractState<'_>) -> Option<String> {
    let params = func.child_by_field_name("parameters")?;
    let mut cursor = params.walk();
    for param in params.named_children(&mut cursor) {
        if !matches!(param.kind(), "typed_parameter" | "typed_default_parameter") {
            continue;
        }
        let param_name = param
            .child_by_field_name("name")
            .or_else(|| param.named_child(0))
            .map(|n| state.node_text(n).trim());
        if param_name == Some(name) {
            return annotation_type(param.child_by_field_name("type")?, state);
        }
    }
    None
}

/// First typed assignment to `name` inside `scope`, not looking into nested functions or classes.
fn assigned_type(scope: Node<'_>, name: &str, state: &ExtractState<'_>) -> Option<String> {
    let mut stack = vec![scope];
    while let Some(node) = stack.pop() {
        if node.kind() == "assignment"
            && let Some(left) = node.child_by_field_name("left")
            && left.kind() == "identifier"
            && state.node_text(left).trim() == name
            && let Some(found) = assignment_type(node, state)
        {
            return Some(found);
        }
        let mut cursor = node.walk();
        let children: Vec<Node<'_>> = node
            .named_children(&mut cursor)
            .filter(|c| !matches!(c.kind(), "function_definition" | "class_definition"))
            .collect();
        stack.extend(children.into_iter().rev());
    }
    None
}

/// The type an assignment gives its target: its annotation, else its value's type.
fn assignment_type(assignment: Node<'_>, state: &ExtractState<'_>) -> Option<String> {
    if let Some(annotation) = assignment.child_by_field_name("type") {
        return annotation_type(annotation, state);
    }
    let right = assignment.child_by_field_name("right")?;
    match right.kind() {
        "identifier" => {
            let source = state.node_text(right).trim();
            let target = assignment.child_by_field_name("left").map(|l| state.node_text(l).trim());
            if target == Some(source) {
                return None;
            }
            local_type(source, assignment, state)
        }
        _ => value_type(right, state),
    }
}

/// A typed attribute of a class: `self.llm = build_llm(cfg)`, `self.tts: TTS`, `limit: int = 3`.
pub struct ClassAttribute {
    pub name: String,
    pub type_spec: String,
    pub span: (u32, u32),
}

/// The attributes `class_node` assigns with a type that can be known, first assignment wins.
pub fn class_attributes(class_node: Node<'_>, state: &ExtractState<'_>) -> Vec<ClassAttribute> {
    let Some(body) = class_node.child_by_field_name("body") else {
        return Vec::new();
    };
    let mut found: Vec<ClassAttribute> = Vec::new();
    let mut stack = vec![body];
    while let Some(node) = stack.pop() {
        if node.kind() == "assignment"
            && let Some(name) = attribute_target(node, body, state)
            && !found.iter().any(|attr| attr.name == name)
            && let Some(type_spec) = assignment_type(node, state)
            // `int`, `str`, `list`: builtins lead nowhere in the graph.
            && (type_spec.ends_with("()") || type_spec.starts_with(|c: char| c.is_ascii_uppercase()))
        {
            found.push(ClassAttribute { name, type_spec, span: ExtractState::span_of(node) });
        }
        let mut cursor = node.walk();
        let children: Vec<Node<'_>> =
            node.named_children(&mut cursor).filter(|c| c.kind() != "class_definition").collect();
        stack.extend(children.into_iter().rev());
    }
    found.sort_by_key(|attr| attr.span.0);
    found
}

/// `x` for `self.x = ...` anywhere in the class, or `x: T = ...` directly in its body.
fn attribute_target(
    assignment: Node<'_>,
    body: Node<'_>,
    state: &ExtractState<'_>,
) -> Option<String> {
    let left = assignment.child_by_field_name("left")?;
    match left.kind() {
        "attribute" => {
            let object = left.child_by_field_name("object")?;
            if state.node_text(object).trim() != "self" {
                return None;
            }
            Some(state.node_text(left.child_by_field_name("attribute")?).trim().to_owned())
        }
        "identifier" if assignment.parent().and_then(|p| p.parent()) == Some(body) => {
            Some(state.node_text(left).trim().to_owned())
        }
        _ => None,
    }
}

/// Most classes a factory's inferred return type lists.
const MAX_RETURN_CLASSES: usize = 4;

/// The class a function returns: its annotation, else the classes its `return Foo(...)`
/// statements build (`BedrockLlm | OpenAiLlm` for a factory that picks one by configuration).
pub fn return_type(func: Node<'_>, state: &ExtractState<'_>) -> Option<String> {
    if let Some(annotation) = func.child_by_field_name("return_type") {
        return annotation_type(annotation, state);
    }
    let body = func.child_by_field_name("body")?;
    let mut found: Vec<String> = Vec::new();
    let mut stack = vec![body];
    while let Some(node) = stack.pop() {
        if node.kind() == "return_statement" {
            let ty = node.named_child(0).and_then(|value| value_type(value, state))?;
            if ty.ends_with("()") {
                return None;
            }
            if !found.contains(&ty) {
                found.push(ty);
            }
            if found.len() > MAX_RETURN_CLASSES {
                return None;
            }
        }
        let mut cursor = node.walk();
        let children: Vec<Node<'_>> = node
            .named_children(&mut cursor)
            .filter(|c| !matches!(c.kind(), "function_definition" | "class_definition" | "lambda"))
            .collect();
        stack.extend(children);
    }
    found.sort();
    (!found.is_empty()).then(|| found.join(" | "))
}

/// `callee` with its receiver replaced by the receiver's type: `self.llm.stream` in class
/// `Orchestrator` gives `Orchestrator.llm.stream`, `super().__init__` gives `Base.__init__`, and
/// `orch.reset` gives `Orchestrator.reset` when `orch = Orchestrator(...)`. `None` keeps `callee`.
pub fn typed_callee(callee: &str, at: Node<'_>, state: &ExtractState<'_>) -> Option<String> {
    if let Some(after) = callee.strip_prefix("super(") {
        let (_, rest) = after.split_once(").")?;
        let class = enclosing_class(enclosing_function(at, state)?.0)?;
        let base = class_bases(class, state).into_iter().next()?;
        return Some(format!("{base}.{rest}"));
    }
    let (root, rest) = callee.split_once('.')?;
    if !is_identifier(root) {
        return None;
    }
    let receiver = match root {
        "self" | "cls" => enclosing_class_name(enclosing_function(at, state)?.0, state)?,
        _ if root.starts_with(|c: char| c.is_ascii_lowercase() || c == '_') => {
            local_type(root, at, state)?
        }
        _ => return None,
    };
    Some(format!("{receiver}.{rest}"))
}

fn last_segment(text: &str) -> &str {
    text.rsplit('.').next().unwrap_or(text).trim()
}

fn is_identifier(text: &str) -> bool {
    !text.is_empty()
        && text.chars().all(|c| c.is_alphanumeric() || c == '_')
        && !text.starts_with(|c: char| c.is_ascii_digit())
}
