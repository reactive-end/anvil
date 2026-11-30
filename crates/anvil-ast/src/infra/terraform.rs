//! Terraform blocks as symbols (`aws_instance.this`, `module.server`, `var.region`) and the
//! references between them as edges: `module.server.ip` inside a resource is a call to the
//! `module.server` block, a local `source = "../modules/server"` imports that module's folder.
//!
//! Edge targets: `tf:<address>` for a reference resolved inside the same Terraform module
//! (folder), `tfdir:<repo-relative folder>` for a module source.

use anvil_core::traits::{EdgeKind, EdgeRef, SymbolDef, SymbolKind};

use super::{join_relative, parent_dir, push_edge};

/// Words that look like `type.name` references but are Terraform's own.
const RESERVED_ROOTS: &[&str] =
    &["each", "count", "path", "self", "terraform", "local", "var", "module", "data"];

struct Block {
    address: String,
    start: u32,
}

/// Running state of one file's scan.
struct Scan<'a> {
    file: &'a str,
    is_tfvars: bool,
    symbols: Vec<SymbolDef>,
    edges: Vec<EdgeRef>,
    depth: usize,
    current: Option<Block>,
    in_locals: bool,
}

/// Symbols and edges of one Terraform file.
pub fn analyze(file: &str, source: &str) -> (Vec<SymbolDef>, Vec<EdgeRef>) {
    let mut scan = Scan {
        file,
        is_tfvars: file.ends_with(".tfvars"),
        symbols: Vec::new(),
        edges: Vec::new(),
        depth: 0,
        current: None,
        in_locals: false,
    };
    let mut in_comment = false;
    for (idx, raw) in source.lines().enumerate() {
        let line_no = idx as u32 + 1;
        let line = strip_comments(raw, &mut in_comment);
        scan.line(&line, line_no);
    }
    (scan.symbols, scan.edges)
}

impl Scan<'_> {
    fn line(&mut self, line: &str, line_no: u32) {
        let trimmed = line.trim();
        if self.depth == 0 && !trimmed.is_empty() {
            self.top_level(trimmed, line_no);
        } else if self.in_locals
            && self.depth == 1
            && let Some(name) = assignment_name(trimmed)
        {
            let local =
                symbol(self.file, format!("local.{name}"), SymbolKind::Variable, line_no, None);
            self.symbols.push(local);
        }
        self.inside_block(line, line_no);
        self.depth = apply_braces(line, self.depth);
        if self.depth == 0 {
            self.close(line_no);
        }
    }

    /// A block header, `locals {`, or a `name = value` of a `.tfvars` file.
    fn top_level(&mut self, trimmed: &str, line_no: u32) {
        if let Some((address, kind, signature)) = block_header(trimmed) {
            self.current = Some(Block { address: address.clone(), start: line_no });
            self.symbols.push(symbol(self.file, address, kind, line_no, signature));
        } else if trimmed.starts_with("locals") {
            self.in_locals = true;
        } else if self.is_tfvars
            && let Some(name) = assignment_name(trimmed)
        {
            self.edge(None, format!("tf:var.{name}"), EdgeKind::Calls, line_no);
        }
    }

    /// A module's local `source`, and every reference the current block makes.
    fn inside_block(&mut self, line: &str, line_no: u32) {
        let Some(address) = self.current.as_ref().map(|b| b.address.clone()) else {
            return;
        };
        let owner = Some(address.clone());
        if self.depth == 1
            && let Some(name) = address.strip_prefix("module.")
            && let Some(src) = source_path(line.trim())
            && let Some(dir) = join_relative(parent_dir(self.file), &src)
        {
            self.edge(owner.clone(), format!("tfdir:{dir}"), EdgeKind::Imports, line_no);
            if let Some(sym) = self.symbols.iter_mut().rev().find(|s| s.qualified_name == address) {
                sym.signature = Some(format!("module \"{name}\" source = \"{src}\""));
            }
        }
        for reference in references(line) {
            if reference != address {
                self.edge(owner.clone(), format!("tf:{reference}"), EdgeKind::Calls, line_no);
            }
        }
    }

    /// Back at the top level: the open block ends on this line.
    fn close(&mut self, line_no: u32) {
        self.in_locals = false;
        let Some(block) = self.current.take() else {
            return;
        };
        if let Some(sym) = self.symbols.iter_mut().rev().find(|s| s.qualified_name == block.address)
        {
            sym.end_line = line_no.max(block.start);
        }
    }

    fn edge(&mut self, source_symbol: Option<String>, target: String, kind: EdgeKind, line: u32) {
        push_edge(&mut self.edges, self.file, source_symbol, target, kind, line);
    }
}

/// `resource "aws_instance" "this" {` and the other top-level blocks the graph names.
fn block_header(line: &str) -> Option<(String, SymbolKind, Option<String>)> {
    let keyword = line.split_whitespace().next()?;
    let labels = quoted_labels(line);
    let (address, kind) = match (keyword, labels.as_slice()) {
        ("resource", [kind, name, ..]) => (format!("{kind}.{name}"), SymbolKind::Class),
        ("data", [kind, name, ..]) => (format!("data.{kind}.{name}"), SymbolKind::Class),
        ("module", [name, ..]) => (format!("module.{name}"), SymbolKind::Module),
        ("variable", [name, ..]) => (format!("var.{name}"), SymbolKind::Variable),
        ("output", [name, ..]) => (format!("output.{name}"), SymbolKind::Constant),
        _ => return None,
    };
    let signature = line.trim_end_matches('{').trim().to_owned();
    Some((address, kind, Some(signature)))
}

fn symbol(
    file: &str,
    address: String,
    kind: SymbolKind,
    line: u32,
    signature: Option<String>,
) -> SymbolDef {
    SymbolDef {
        name: address.clone(),
        qualified_name: address,
        kind,
        file: file.to_owned(),
        line,
        end_line: line,
        signature,
        exported: true,
    }
}

/// The strings in double quotes on a block header line.
fn quoted_labels(line: &str) -> Vec<String> {
    line.split('"').skip(1).step_by(2).map(str::to_owned).collect()
}

/// `name` for `name = value` (not `==`).
fn assignment_name(line: &str) -> Option<String> {
    let (name, rest) = line.split_once('=')?;
    if rest.starts_with('=') {
        return None;
    }
    let name = name.trim().trim_matches('"');
    is_name(name).then(|| name.to_owned())
}

/// The local path of `source = "../modules/server"`; registry and git sources are not files.
fn source_path(line: &str) -> Option<String> {
    let (key, value) = line.split_once('=')?;
    if key.trim() != "source" {
        return None;
    }
    let value = value.trim().trim_matches('"');
    (value.starts_with("./") || value.starts_with("../")).then(|| value.to_owned())
}

/// Addresses referenced on a line: `module.x`, `var.x`, `local.x`, `data.t.n`, `type.name`.
fn references(line: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let code = without_string_text(line);
    let words: Vec<&str> = code
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-'))
        .filter(|w| w.contains('.'))
        .collect();
    for word in words {
        let parts: Vec<&str> = word.split('.').collect();
        let address = match parts.as_slice() {
            ["module" | "var" | "local", name, ..] if is_name(name) => {
                format!("{}.{name}", parts[0])
            }
            ["data", kind, name, ..] if is_name(kind) && is_name(name) => {
                format!("data.{kind}.{name}")
            }
            [kind, name, ..]
                if kind.contains('_')
                    && !RESERVED_ROOTS.contains(kind)
                    && kind
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                    && is_name(name) =>
            {
                format!("{kind}.{name}")
            }
            _ => continue,
        };
        if !out.contains(&address) {
            out.push(address);
        }
    }
    out
}

/// `line` with the literal text of strings blanked; `${...}` interpolations stay, they are code.
fn without_string_text(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_string = false;
    let mut interp = 0usize;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if in_string && interp == 0 {
            if c == '"' {
                in_string = false;
            } else if c == '$' && chars.peek() == Some(&'{') {
                chars.next();
                interp = 1;
                out.push(' ');
            }
            continue;
        }
        match c {
            '"' if interp == 0 => in_string = true,
            '{' if interp > 0 => interp += 1,
            '}' if interp > 0 => {
                interp -= 1;
                out.push(' ');
                continue;
            }
            _ => {}
        }
        out.push(c);
    }
    out
}

fn is_name(text: &str) -> bool {
    !text.is_empty()
        && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        && !text.starts_with(|c: char| c.is_ascii_digit())
}

/// The line without `#`, `//`, and `/* */` comments (strings are kept whole).
fn strip_comments(line: &str, in_block: &mut bool) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_string = false;
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if *in_block {
            if line[i..].starts_with("*/") {
                *in_block = false;
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        let c = bytes[i];
        if c == b'"' {
            in_string = !in_string;
        } else if !in_string {
            if c == b'#' || line[i..].starts_with("//") {
                break;
            }
            if line[i..].starts_with("/*") {
                *in_block = true;
                i += 2;
                continue;
            }
        }
        let ch_len = line[i..].chars().next().map_or(1, char::len_utf8);
        out.push_str(&line[i..i + ch_len]);
        i += ch_len;
    }
    out
}

/// Brace depth after `line`, counting braces outside strings.
fn apply_braces(line: &str, mut depth: usize) -> usize {
    let mut in_string = false;
    for c in line.chars() {
        match c {
            '"' => in_string = !in_string,
            '{' if !in_string => depth += 1,
            '}' if !in_string => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    depth
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_become_symbols_and_references_become_edges() {
        let src = r#"
variable "instance_type" {
  default = "g6.4xlarge" # GPU
}

module "server" {
  source        = "../../../modules/server"
  instance_type = var.instance_type
}

resource "aws_route53_record" "llm" {
  records = [module.server.private_ip]
}
"#;
        let (symbols, edges) = analyze("terraform/envs/dev/llm/main.tf", src);
        let names: Vec<_> = symbols.iter().map(|s| s.qualified_name.as_str()).collect();
        assert_eq!(names, ["var.instance_type", "module.server", "aws_route53_record.llm"]);
        assert_eq!(symbols[1].end_line, 9);
        let targets: Vec<_> = edges
            .iter()
            .map(|e| (e.source_symbol.as_deref().unwrap_or(""), e.target_path_or_symbol.as_str()))
            .collect();
        assert!(
            targets.contains(&("module.server", "tfdir:terraform/modules/server")),
            "{targets:?}"
        );
        assert!(targets.contains(&("module.server", "tf:var.instance_type")), "{targets:?}");
        assert!(targets.contains(&("aws_route53_record.llm", "tf:module.server")), "{targets:?}");
        assert!(!targets.iter().any(|(_, t)| t.contains("g6")), "strings are not references");
    }

    #[test]
    fn registry_sources_and_builtin_roots_are_not_edges() {
        let src = "module \"vpc\" {\n  source = \"terraform-aws-modules/vpc/aws\"\n  name = \"${path.module}-${count.index}\"\n}\n";
        let (_, edges) = analyze("main.tf", src);
        assert!(edges.is_empty(), "{edges:?}");
    }
}
