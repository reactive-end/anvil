---
type: Code Module
title: extractors
description: "Single-pass tree-sitter extractors that record each file's symbols and raw edges (imports, calls, inheritance, HTTP routes, template renders) for the code graph."
status: draft
generated:
  by: anvil/0.14.6
  at: "2026-12-21T22:57:36.590Z"
sources:
  - id: extractors
    resource: "../../../../crates/anvil-ast/src/extractors/"
    title: crates/anvil-ast/src/extractors/**
    last_modified: "2026-12-19T11:24:13-04:00"
  - id: extractors.rs
    resource: "../../../../crates/anvil-ast/src/extractors.rs"
    title: crates/anvil-ast/src/extractors.rs
    last_modified: "2026-12-19T11:24:13-04:00"
x-anvil-paths:
  - crates/anvil-ast/src/extractors/**
  - crates/anvil-ast/src/extractors.rs
x-anvil-synced-commit: 2374acae0854
x-anvil-synced-digest: 2b8fe63dee5dc2d3
---

# Purpose

The code graph and the Tier 0 rules need the same parse; one AST walk per file produces the facts the graph is built from while the rules run alongside.

# Responsibilities

Walks each file's tree-sitter AST once per language and records its symbols and raw edges
(imports, re-exports, calls, extends/implements, routes, template renders) as `FileFacts`. It
names import targets as written; turning them into graph nodes is the resolvers' job in
`anvil-graph`.

In Rust, the arguments of a macro (`format!`, `assert!`, `vec!`, `json!`) are a token tree, not
expressions: `extract_macro_calls` reads the calls out of the tokens (a path followed by a
parenthesised group). Attributes and `macro_rules!` definitions are skipped: they hold no calls.

# Public interface

<!-- anvil:outline:start -->
- `module` `angular_html` - `crates/anvil-ast/src/extractors.rs:3`
- `module` `blade` - `crates/anvil-ast/src/extractors.rs:4`
- `module` `css` - `crates/anvil-ast/src/extractors.rs:5`
- `module` `dart` - `crates/anvil-ast/src/extractors.rs:6`
- `module` `http_route` - `crates/anvil-ast/src/extractors.rs:7`
- `module` `kotlin` - `crates/anvil-ast/src/extractors.rs:8`
- `module` `php` - `crates/anvil-ast/src/extractors.rs:10`
- `module` `python` - `crates/anvil-ast/src/extractors.rs:11`
- `module` `rust` - `crates/anvil-ast/src/extractors.rs:14`
- `module` `typescript` - `crates/anvil-ast/src/extractors.rs:15`
- `class` `ExtractState` - `crates/anvil-ast/src/extractors.rs:26`
- `method` `new` - `crates/anvil-ast/src/extractors.rs:36`
- `method` `node_text` - `crates/anvil-ast/src/extractors.rs:41`
- `method` `line_of` - `crates/anvil-ast/src/extractors.rs:46`
- `method` `end_line_of` - `crates/anvil-ast/src/extractors.rs:51`
- `method` `span_of` - `crates/anvil-ast/src/extractors.rs:58`
- `method` `unquote` - `crates/anvil-ast/src/extractors.rs:63`
- `method` `sanitize_call_target` - `crates/anvil-ast/src/extractors.rs:76`
- `method` `push_symbol` - `crates/anvil-ast/src/extractors.rs:89`
- `method` `push_edge` - `crates/anvil-ast/src/extractors.rs:115`
- `function` `collect_file_facts` - `crates/anvil-ast/src/extractors.rs:136`
- `function` `visit_node` - `crates/anvil-ast/src/extractors/angular_html.rs:9`
- `function` `visit_node` - `crates/anvil-ast/src/extractors/blade.rs:13`
- `function` `visit_node` - `crates/anvil-ast/src/extractors/css.rs:9`
- `function` `visit_node` - `crates/anvil-ast/src/extractors/dart.rs:9`
- `function` `join_route_paths` - `crates/anvil-ast/src/extractors/http_route.rs:5`
- `constant` `GLOBAL_PREFIX_KEY` - `crates/anvil-ast/src/extractors/http_route.rs:17`
- `function` `global_prefix_target` - `crates/anvil-ast/src/extractors/http_route.rs:22`
- `function` `normalize_route_target` - `crates/anvil-ast/src/extractors/http_route.rs:42`
- `function` `visit_node` - `crates/anvil-ast/src/extractors/kotlin.rs:10`
- `function` `enclosing_class` - `crates/anvil-ast/src/extractors/kotlin.rs:36`
- `function` `typed_callee` - `crates/anvil-ast/src/extractors/kotlin_types.rs:10`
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
- `function` `visit_node` - `crates/anvil-ast/src/extractors/python.rs:11`
- `function` `extract_http_call` - `crates/anvil-ast/src/extractors/python_http.rs:11`
- `function` `enclosing_class` - `crates/anvil-ast/src/extractors/python_types.rs:13`
- `function` `enclosing_class_name` - `crates/anvil-ast/src/extractors/python_types.rs:25`
- `function` `enclosing_function` - `crates/anvil-ast/src/extractors/python_types.rs:31`
- `function` `class_bases` - `crates/anvil-ast/src/extractors/python_types.rs:51`
- `function` `annotation_type` - `crates/anvil-ast/src/extractors/python_types.rs:64`
- `function` `value_type` - `crates/anvil-ast/src/extractors/python_types.rs:75`
- `function` `local_type` - `crates/anvil-ast/src/extractors/python_types.rs:145`
- `class` `ClassAttribute` - `crates/anvil-ast/src/extractors/python_types.rs:223`
- `function` `class_attributes` - `crates/anvil-ast/src/extractors/python_types.rs:230`
- ... and 18 more exported symbols
<!-- anvil:outline:end -->

# Invariants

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
- Calls start from the symbol that makes them, not the file: Python and Kotlin functions and
  methods (`Class.fn`), TypeScript methods (`Class.method`, `Class.constructor`, now a symbol),
  function declarations and top-level arrow functions. Module-level calls keep the file. An
  `abstract class` is a class like any other (the grammar gives it its own node kind).
- TypeScript interface method signatures and abstract methods are `Contract.method` symbols, so a
  call through a field or parameter typed with the interface resolves to the member it declares.
  A class's overload signatures are not symbols: its `method_definition` is.
- TypeScript `new X(...)` is a call to `X`, so code (and tests) that build a class by hand use
  it; an unresolved `new Date()` stays an external call, like Python's `ValueError(...)`.
- Terraform (`.tf`, `.tfvars`, `.hcl`) and shell (`.sh`, `.bash`, `.zsh`, `.ps1`) are read by
  the hand-written `infra` analyzers: blocks become symbols (`aws_instance.this`,
  `module.server`, `var.x`, `local.x`, `output.x`), references become `tf:` calls, local module
  sources `tfdir:` imports; script functions become symbols, sourced or run files `script:`
  edges, `cd`/`-chdir` folders `dir:` imports.
- Kotlin `import pkg.*` keeps its `.*`.
- TypeScript `export { a }` of an imported `a` (no `from`) emits a `ReExports` edge to that
  import's source, like `export { a } from './x'`.
- TypeScript HTTP calls become `CallsRoute` edges (`route:<METHOD> <path>`) for `fetch` and the
  project's own wrappers around it (`fetchWithAuth`, `authFetch`: any callee whose name contains
  `fetch`), axios and Angular-style `http.get`, and `openapi-fetch` clients (`client.GET('/x')`,
  the verb in capitals). A URL built by a call (`apiUrl('/v1/x')`) is read from its first
  argument. `app.setGlobalPrefix('v1')` emits the `ExposesRoute` target `route-prefix:/v1`
  (`route-prefix:*` when the prefix is a constant); controllers keep their declared paths.
- TypeScript HTTP calls also recognize `WS` routes for `io(url)` and `new WebSocket(url)`; plain `fetch(url)` (or non-spread object options without `method`) defaults to `GET` instead of `ANY`, and `@WebSocketGateway` emits `route:WS <namespace>`.
- TypeScript and Kotlin dotted calls rewrite local/field/parameter receivers to `TypeName.member` (`typescript/types.rs`, `kotlin_types.rs`) and keep unknown lowercase receivers unchanged; chained or overly long TypeScript member calls emit a leading dot (`.then`, `.update`) so they never collide with bare calls.
- TypeScript JSX calls and `UsesProp` edges are attributed to the enclosing component or top-level wrapper (`const Foo = forwardRef(...)` / `memo(...)`).
- Python HTTP calls (`python_http.rs`) emit `CallsRoute` edges for `httpx`/`requests`/client calls and class-scoped `self.<helper>(method, path)` wrappers around `httpx.Client(base_url=...)`, resolving module-level string constants and f-string path parameters.
- NestJS extraction (`typescript/frameworks.rs`) also follows `{ useClass, useExisting, inject }` providers, `...spread` provider arrays, `exports`, `TypeOrmModule.forFeature([...])` / `forwardRef(...)`, top-level provider array constants, and `@UseGuards` / `@UseInterceptors` / `@UseFilters`.
- Rust `use` paths inside inline `mod name { ... }` blocks are rewritten relative to the file's
  own module: the `super`s an inline module consumes become `self`, and `use super::*` in
  `mod tests` (the file itself) emits nothing.

# Dependencies

tree-sitter grammars per language, `anvil-core` types, and [rules](../rules/overview.md), which run in the same walk.

# Related

- [resolvers](../../anvil-graph/resolvers/overview.md)
