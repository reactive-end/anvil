---
type: Code Module
title: extractors
description: "17 source files, 56 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-30T05:15:19.917Z"
x-anvil-paths:
  - crates/anvil-ast/src/extractors/**
  - crates/anvil-ast/src/extractors.rs
x-anvil-synced-commit: 45c495f234c7
x-anvil-synced-digest: 0349f88ba1335698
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
- `function` `visit_node` - `crates/anvil-ast/src/extractors/rust.rs:9`
- `function` `visit_node` - `crates/anvil-ast/src/extractors/typescript.rs:14`
- `function` `clean_callee` - `crates/anvil-ast/src/extractors/typescript/calls.rs:9`
- `function` `collect_decorators` - `crates/anvil-ast/src/extractors/typescript/frameworks.rs:9`
- `function` `classify_class_decorators` - `crates/anvil-ast/src/extractors/typescript/frameworks.rs:30`
- `function` `find_object_string` - `crates/anvil-ast/src/extractors/typescript/frameworks.rs:142`
- `function` `extract_class_heritage` - `crates/anvil-ast/src/extractors/typescript/frameworks.rs:190`
- `function` `extract_di_params` - `crates/anvil-ast/src/extractors/typescript/frameworks.rs:218`
- `function` `extract_http_call` - `crates/anvil-ast/src/extractors/typescript/http_calls.rs:10`
- `function` `extract_method_routes` - `crates/anvil-ast/src/extractors/typescript/nest_routes.rs:12`
<!-- anvil:outline:end -->

## Invariants

Import targets keep what resolution needs:

- Python `from . import a, b` emits `.a` and `.b` (each may be a submodule), other
  `from X import ...` statements emit `X`.
- Kotlin `import pkg.*` keeps its `.*`.
- Rust `use` paths inside inline `mod name { ... }` blocks are rewritten relative to the file's
  own module: the `super`s an inline module consumes become `self`, and `use super::*` in
  `mod tests` (the file itself) emits nothing.

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

- [resolvers](../../anvil-graph/resolvers/overview.md)
