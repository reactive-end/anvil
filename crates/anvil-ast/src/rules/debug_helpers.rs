//! Tier 0 rule: block debugging leftovers the pending change adds: `console.log`-style calls in a
//! TypeScript/JavaScript module, `debugger;`, Rust `dbg!`, Python `breakpoint()` /
//! `pdb.set_trace()`, Dart `debugger()` and `print()` in `lib/`. PHP's `dd()`/`dump()` and
//! GDScript's `breakpoint` report under the same rule id (see `php_hygiene`, `godot`).
//!
//! `console.log` counts only in library code: a module that exports something and is no test,
//! script, CLI, or config file, since an entry point that prints is doing its job. A real log line
//! goes through `console.error`/`console.warn` or the project's logger.

use anvil_core::test_tampering::is_test_file;
use anvil_core::traits::Language;
use tree_sitter::Node;

use super::{Finding, RuleState, report_error};

/// Rule id; reported only on lines the pending change touches (see `rules::NEW_CODE_ONLY_RULES`).
pub const RULE: &str = "no-debug-helpers";

const CONSOLE_DEBUG_METHODS: &[&str] = &["log", "debug", "trace", "dir", "dirxml", "table"];

/// Directories whose files are programs, not library code: printing there is their output.
const PROGRAM_DIRS: &[&str] = &["scripts/", "script/", "bin/", "cli/", "tools/", "e2e/"];

/// Evaluates the node during the single AST walk.
pub fn check_node(node: Node<'_>, state: &mut RuleState<'_>) {
    let found = match state.language {
        Language::TypeScript | Language::Tsx | Language::JavaScript | Language::Jsx => {
            js_leftover(node, state)
        }
        Language::Rust => rust_leftover(node, state.source),
        Language::Python => python_leftover(node, state.source),
        Language::Dart => dart_leftover(node, state),
        _ => None,
    };
    let Some(what) = found else {
        return;
    };
    let finding = Finding {
        rule: RULE,
        end_line: None,
        message: format!("Debugging leftover `{what}` added"),
        suggestion: "Remove it, or log through `console.error`/`console.warn` or the project's logger; if the output is the contract, add `anvil-allow(no-debug-helpers): <reason> [<ref>]`",
    };
    report_error(node, state, finding);
}

fn text<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    node.utf8_text(source.as_bytes()).unwrap_or_default()
}

fn js_leftover(node: Node<'_>, state: &RuleState<'_>) -> Option<String> {
    if node.kind() == "debugger_statement" {
        return Some("debugger".to_owned());
    }
    if node.kind() != "call_expression" {
        return None;
    }
    let callee =
        node.child_by_field_name("function").filter(|c| c.kind() == "member_expression")?;
    let object = callee.child_by_field_name("object")?;
    let method = text(callee.child_by_field_name("property")?, state.source);
    let is_debug_call = text(object, state.source) == "console"
        && CONSOLE_DEBUG_METHODS.contains(&method)
        && is_library_module(state);
    is_debug_call.then(|| format!("console.{method}"))
}

/// A module other files import (it exports something) that is not a test, script, or config.
fn is_library_module(state: &RuleState<'_>) -> bool {
    let path = state.file.replace('\\', "/").to_ascii_lowercase();
    let name = path.rsplit('/').next().unwrap_or(&path);
    let is_program = is_test_file(&path)
        || PROGRAM_DIRS
            .iter()
            .any(|dir| path.starts_with(dir) || path.contains(&format!("/{dir}")))
        || name.contains(".config.")
        || name.contains(".stories.")
        || state.source.starts_with("#!");
    !is_program && exports_something(state)
}

fn exports_something(state: &RuleState<'_>) -> bool {
    let Some(root) = state.root else {
        return false;
    };
    let mut cursor = root.walk();
    let has_export =
        root.named_children(&mut cursor).any(|child| child.kind() == "export_statement");
    has_export || state.source.contains("module.exports") || state.source.contains("exports.")
}

fn rust_leftover(node: Node<'_>, source: &str) -> Option<String> {
    let is_dbg = node.kind() == "macro_invocation"
        && node.child_by_field_name("macro").is_some_and(|m| text(m, source) == "dbg");
    is_dbg.then(|| "dbg!".to_owned())
}

/// Dart `debugger()`, and `print()` in a package's `lib/` (the `avoid_print` lint's scope).
fn dart_leftover(node: Node<'_>, state: &RuleState<'_>) -> Option<String> {
    if node.kind() != "call_expression" {
        return None;
    }
    let callee = node.child_by_field_name("function").filter(|f| f.kind() == "identifier")?;
    let name = text(callee, state.source);
    let path = state.file.replace('\\', "/");
    let in_lib = (path.starts_with("lib/") || path.contains("/lib/")) && !is_test_file(&path);
    (name == "debugger" || (name == "print" && in_lib)).then(|| format!("{name}()"))
}

fn python_leftover(node: Node<'_>, source: &str) -> Option<String> {
    if node.kind() != "call" {
        return None;
    }
    let callee = text(node.child_by_field_name("function")?, source);
    matches!(callee, "breakpoint" | "pdb.set_trace" | "ipdb.set_trace" | "pudb.set_trace")
        .then(|| format!("{callee}()"))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use anvil_core::config::AnvilConfig;

    fn rule_lines(path: &str, src: &str) -> Vec<u32> {
        let facts =
            crate::analyze_file(Path::new(path), src, &AnvilConfig::default()).expect("parse");
        facts.diagnostics.iter().filter(|d| d.rule == super::RULE).map(|d| d.line).collect()
    }

    #[test]
    fn console_debug_calls_in_a_library_module() {
        let src = "export function total(xs: number[]): number {\n  console.log(\"debug\", xs);\n  console.error(\"kept\");\n  debugger;\n  return xs.length;\n}\n";
        assert_eq!(rule_lines("src/math.ts", src), vec![2, 4]);
    }

    #[test]
    fn programs_tests_and_entry_points_may_print() {
        let module = "export function run(): void {\n  console.log(\"done\");\n}\n";
        assert!(rule_lines("scripts/release.ts", module).is_empty());
        assert!(rule_lines("src/cli/main.ts", module).is_empty());
        assert!(rule_lines("src/math.test.ts", module).is_empty());
        assert!(rule_lines("vite.config.ts", module).is_empty());
        let entry = "import { start } from \"./app\";\nstart();\nconsole.log(\"listening\");\n";
        assert!(rule_lines("src/server.ts", entry).is_empty(), "no export: an entry point");
        let shebang = "#!/usr/bin/env node\nexport const x = 1;\nconsole.log(x);\n";
        assert!(rule_lines("src/run.js", shebang).is_empty());
    }

    #[test]
    fn dart_print_in_lib_and_debugger_anywhere() {
        let src = "void total(List<int> xs) {
  print(xs);
  debugger();
  log(xs);
}
";
        assert_eq!(rule_lines("lib/src/math.dart", src), vec![2, 3]);
        assert_eq!(rule_lines("bin/tool.dart", src), vec![3]);
        assert_eq!(rule_lines("test/math_test.dart", src), vec![3]);
    }

    #[test]
    fn rust_dbg_and_python_breakpoints() {
        let rust = "pub fn total(xs: &[u32]) -> u32 {\n    let sum = dbg!(xs.iter().sum());\n    println!(\"{sum}\");\n    sum\n}\n";
        assert_eq!(rule_lines("src/lib.rs", rust), vec![2]);
        let py = "import pdb\n\ndef total(xs):\n    breakpoint()\n    pdb.set_trace()\n    print(xs)\n    return sum(xs)\n";
        assert_eq!(rule_lines("app/math.py", py), vec![4, 5]);
    }
}
