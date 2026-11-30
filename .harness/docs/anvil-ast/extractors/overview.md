---
type: Code Module
title: extractors
description: "17 source files, 56 exported symbols."
status: draft
generated:
  by: anvil/0.9.0
  at: "2026-11-30T16:16:25.863Z"
x-anvil-paths:
  - crates/anvil-ast/src/extractors/**
  - crates/anvil-ast/src/extractors.rs
x-anvil-synced-commit: a92014c694ec
x-anvil-synced-digest: 6ffcb51d902c00b4
---
# extractors

## Purpose

17 source files, 56 exported symbols.

## Responsibilities

Walks each file's tree-sitter AST once per language and records its symbols and raw edges
(imports, re-exports, calls, extends/implements, routes, template renders) as `FileFacts`. It
names import targets as written; turning them into graph nodes is the resolvers' job in
`anvil-graph`.

## Public interface

<!-- anvil:outline:start -->
- `module` `angular_html` - `crates/anvil-ast/src/extractors.rs:3`
- `module` `blade` - `crates/anvil-ast/src/extractors.rs:4`
- `module` `css` - `crates/anvil-ast/src/extractors.rs:5`
- `module` `dart` - `crates/anvil-ast/src/extractors.rs:6`
- `module` `http_route` - `crates/anvil-ast/src/extractors.rs:7`
- `module` `kotlin` - `crates/anvil-ast/src/extractors.rs:8`
- `module` `php` - `crates/anvil-ast/src/extractors.rs:9`
- `module` `python` - `crates/anvil-ast/src/extractors.rs:10`
- `module` `rust` - `crates/anvil-ast/src/extractors.rs:11`
- `module` `typescript` - `crates/anvil-ast/src/extractors.rs:12`
- `class` `ExtractState` - `crates/anvil-ast/src/extractors.rs:23`
- `method` `new` - `crates/anvil-ast/src/extractors.rs:33`
- `method` `node_text` - `crates/anvil-ast/src/extractors.rs:38`
- `method` `line_of` - `crates/anvil-ast/src/extractors.rs:43`
- `method` `end_line_of` - `crates/anvil-ast/src/extractors.rs:48`
- `method` `span_of` - `crates/anvil-ast/src/extractors.rs:55`
- `method` `unquote` - `crates/anvil-ast/src/extractors.rs:60`
- `method` `sanitize_call_target` - `crates/anvil-ast/src/extractors.rs:73`
- `method` `push_symbol` - `crates/anvil-ast/src/extractors.rs:86`
- `method` `push_edge` - `crates/anvil-ast/src/extractors.rs:112`
- `function` `collect_file_facts` - `crates/anvil-ast/src/extractors.rs:133`
- `function` `visit_node` - `crates/anvil-ast/src/extractors/angular_html.rs:9`
- `function` `visit_node` - `crates/anvil-ast/src/extractors/blade.rs:13`
- `function` `visit_node` - `crates/anvil-ast/src/extractors/css.rs:9`
- `function` `visit_node` - `crates/anvil-ast/src/extractors/dart.rs:9`
- `function` `join_route_paths` - `crates/anvil-ast/src/extractors/http_route.rs:5`
- `function` `normalize_route_target` - `crates/anvil-ast/src/extractors/http_route.rs:22`
- `function` `visit_node` - `crates/anvil-ast/src/extractors/kotlin.rs:10`
- `module` `laravel` - `crates/anvil-ast/src/extractors/php.rs:3`
- `function` `visit_node` - `crates/anvil-ast/src/extractors/php.rs:16`
- `function` `enclosing_type_name` - `crates/anvil-ast/src/extractors/php.rs:341`
- `function` `enclosing_callable` - `crates/anvil-ast/src/extractors/php.rs:360`
- `function` `clean_php_name` - `crates/anvil-ast/src/extractors/php.rs:382`
- `function` `visit_scoped_call` - `crates/anvil-ast/src/extractors/php/laravel.rs:16`
- `function` `visit_function_call` - `crates/anvil-ast/src/extractors/php/laravel.rs:41`
- `function` `visit_member_call` - `crates/anvil-ast/src/extractors/php/laravel.rs:55`
- `function` `handle_route_call` - `crates/anvil-ast/src/extractors/php/laravel/routes.rs:5`
- `function` `handle_match_route` - `crates/anvil-ast/src/extractors/php/laravel/routes.rs:47`
- `function` `handle_template_route` - `crates/anvil-ast/src/extractors/php/laravel/routes.rs:66`
- `function` `emit_route_edge` - `crates/anvil-ast/src/extractors/php/laravel/routes.rs:83`
- `function` `emit_resource_routes` - `crates/anvil-ast/src/extractors/php/laravel/routes.rs:96`
- `function` `emit_route_handler_call` - `crates/anvil-ast/src/extractors/php/laravel/routes.rs:128`
- `function` `collect_route_context` - `crates/anvil-ast/src/extractors/php/laravel/routes.rs:164`
- `function` `extract_chain_prefix_and_controller` - `crates/anvil-ast/src/extractors/php/laravel/routes.rs:220`
- `function` `is_laravel_api_route_file` - `crates/anvil-ast/src/extractors/php/laravel/routes.rs:265`
- `function` `visit_node` - `crates/anvil-ast/src/extractors/python.rs:10`
- `function` `enclosing_class` - `crates/anvil-ast/src/extractors/python_types.rs:13`
- `function` `enclosing_class_name` - `crates/anvil-ast/src/extractors/python_types.rs:25`
- `function` `enclosing_function` - `crates/anvil-ast/src/extractors/python_types.rs:31`
- `function` `class_bases` - `crates/anvil-ast/src/extractors/python_types.rs:51`
- `function` `annotation_type` - `crates/anvil-ast/src/extractors/python_types.rs:64`
- `function` `value_type` - `crates/anvil-ast/src/extractors/python_types.rs:75`
- `function` `local_type` - `crates/anvil-ast/src/extractors/python_types.rs:107`
- `class` `ClassAttribute` - `crates/anvil-ast/src/extractors/python_types.rs:185`
- `function` `class_attributes` - `crates/anvil-ast/src/extractors/python_types.rs:192`
- `function` `return_type` - `crates/anvil-ast/src/extractors/python_types.rs:244`
- `function` `typed_callee` - `crates/anvil-ast/src/extractors/python_types.rs:278`
- `function` `visit_node` - `crates/anvil-ast/src/extractors/rust.rs:9`
- `function` `visit_node` - `crates/anvil-ast/src/extractors/typescript.rs:14`
- `function` `clean_callee` - `crates/anvil-ast/src/extractors/typescript/calls.rs:9`
- ... and 7 more exported symbols
<!-- anvil:outline:end -->

## Invariants

Import targets keep what resolution needs:

- Python `from . import a, b` emits `.a` and `.b` (each may be a submodule), other
  `from X import ...` statements emit `X`.
- Python calls carry their caller (`Class.method`) and, when the receiver's type is known, a
  typed target (`python_types`): `self.x.m()` becomes `Class.x.m`, `super().m()` the first
  base's `m`, a local or module variable built by `Foo(...)`, annotated, or a typed parameter
  becomes `Foo.m`, one built by `build(...)` becomes `build().m`. Classes record their bases in
  the signature (`class Foo(A, B)`), functions `def f(params) -> T` (inferred from
  `return Foo(...)` statements, `A | B` for several), and typed attributes become `Variable`
  symbols `Class.attr` with signature `attr: Type` or `attr: factory()`.
- Terraform (`.tf`, `.tfvars`, `.hcl`) and shell (`.sh`, `.bash`, `.zsh`, `.ps1`) are read by
  the hand-written `infra` analyzers: blocks become symbols (`aws_instance.this`,
  `module.server`, `var.x`, `local.x`, `output.x`), references become `tf:` calls, local module
  sources `tfdir:` imports; script functions become symbols, sourced or run files `script:`
  edges, `cd`/`-chdir` folders `dir:` imports.
- Kotlin `import pkg.*` keeps its `.*`.
- Rust `use` paths inside inline `mod name { ... }` blocks are rewritten relative to the file's
  own module: the `super`s an inline module consumes become `self`, and `use super::*` in
  `mod tests` (the file itself) emits nothing.

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

- [resolvers](../../anvil-graph/resolvers/overview.md)
