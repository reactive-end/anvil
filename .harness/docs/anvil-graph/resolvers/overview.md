---
type: Code Module
title: resolvers
description: "Turns the raw edges the extractors emit (imports, calls, inheritance, routes) into graph node ids, with one resolution strategy per language."
status: draft
generated:
  by: anvil/0.14.6
  at: "2026-12-21T22:57:46.368Z"
sources:
  - id: resolvers
    resource: "../../../../crates/anvil-graph/src/resolvers/"
    title: crates/anvil-graph/src/resolvers/**
    last_modified: "2026-12-19T11:24:13-04:00"
  - id: resolvers.rs
    resource: "../../../../crates/anvil-graph/src/resolvers.rs"
    title: crates/anvil-graph/src/resolvers.rs
    last_modified: "2026-12-19T11:24:13-04:00"
x-anvil-paths:
  - crates/anvil-graph/src/resolvers/**
  - crates/anvil-graph/src/resolvers.rs
x-anvil-synced-commit: 2374acae0854
x-anvil-synced-digest: 1517bdc1d6bf7bba
---

# Purpose

An import specifier or a call name means nothing until it points at a file or symbol; resolution is language-specific and needs repository metadata such as tsconfig paths or Cargo crates.

# Responsibilities

Turns the raw edges the extractors emit (import specifiers, call names, extends/implements
targets) into graph node ids, one strategy per language, using repository metadata loaded once
per build or update into `ResolutionContext` (tsconfig scopes, Dart packages, Gradle subprojects,
Cargo crates, Composer PSR-4, Godot project). It does not parse source files; the extractors in
`anvil-ast` do.

- TypeScript/JavaScript: each file follows the closest directory above it with a
  `tsconfig.json` or `tsconfig.app.json` (an app of a monorepo), else the root's configs. Without
  a `baseUrl`, `paths` targets are relative to the config that declared them.
  Calls also look in the files the imported files re-export, up to three levels
  (`ResolutionContext::reexports`, from the graph's `ReExports` edges and the files being
  resolved): `apiUrl` imported from `client.ts`, which re-exports it from `base.ts`, resolves to
  `base.ts`. A barrel whose re-exports change does not re-resolve its importers until they change. Calls resolve strictly: `Owner.member` requires an uppercase owner (walking up to two `Extends` hops), bare calls match top-level `::sym` definitions only, and lowercase/unknown receivers resolve to nothing. Angular's `resolve_html_call` fallback runs only on `.html`/`.htm` files. NestJS `Provides` resolution also accepts lowercase identifiers (such as spread provider arrays).
- Python: relative imports probe the module, then each enclosing package; `from . import x`
  reaches `x.py` when it is a submodule and the package's `__init__.py` otherwise. Absolute
  imports resolve from the root, `src/`, then any source tree of the repository
  (`PythonModules`): `from voz.turno import X` finds `code/voz-local/voz/turno.py`, preferring
  the tree that contains the importer, then the closest one; a single-segment import never
  jumps to another tree (it could be a standard library name). Calls resolve through the
  receiver type the extractor wrote (`Class.attr.method`, `factory().method`): typed
  attributes, a factory's `-> A | B` (the member a shared base defines), base classes up to
  four levels. A bare call names an imported or local symbol; an unknown receiver resolves to
  nothing, never to any method sharing the name.
- Terraform and shell (`infra`): `tf:<address>` names a block in the same folder (a Terraform
  module), `tfdir:<folder>` every `.tf` file of a module source, `script:<path>` the file a
  script runs (next to it, from the root, or by a unique file name), `dir:<folder>` the
  Terraform files a script `cd`s or `-chdir`s into (the folders below it when the last part is
  a variable).
- Kotlin: `import pkg.*` links every other file of the package; `import Type.*` resolves `Type`.
  A bare call resolves to a member of the caller's file, then a top-level symbol of an imported
  or same-package file, never to another class's method of that name. Gradle subprojects are loaded from both the repository root and depth-1 child directories (umbrella repositories). Missing symbols in a package only fall back to `{sym}.kt` or parent type resolution, never to an arbitrary first file. Dotted calls match `Owner.member` for uppercase owners and imported/local top-level functions only for lowercase receivers.
- Rust: bare `use super::*` and `use crate::*` resolve to the parent module file and the crate
  root; the extractor already rewrote the `super`s an inline `mod` consumes. A path that starts
  with neither `crate`, `super`, `self` nor a workspace crate is relative to the file's own
  module, so `pub use audit::run` and `mod audit; audit::run()` reach `audit.rs`. A call looks in
  the caller's file, in the files its imports name, in what those files re-export with `pub use`
  (`reexports.rs`), and, through `use super::*`, in what the parent module imports
  (`rust_symbols.rs`, `reachable`). A crate named on its own (`shop_core::total()`) is its
  `lib.rs`, with that file's re-exports.

# Public interface

<!-- anvil:outline:start -->
- `module` `angular` - `crates/anvil-graph/src/resolvers.rs:3`
- `module` `css` - `crates/anvil-graph/src/resolvers.rs:4`
- `module` `dart` - `crates/anvil-graph/src/resolvers.rs:5`
- `module` `godot` - `crates/anvil-graph/src/resolvers.rs:6`
- `module` `http_routes` - `crates/anvil-graph/src/resolvers.rs:7`
- `module` `infra` - `crates/anvil-graph/src/resolvers.rs:8`
- `module` `kotlin` - `crates/anvil-graph/src/resolvers.rs:9`
- `module` `nestjs` - `crates/anvil-graph/src/resolvers.rs:10`
- `module` `php` - `crates/anvil-graph/src/resolvers.rs:12`
- `module` `python` - `crates/anvil-graph/src/resolvers.rs:13`
- `module` `python_modules` - `crates/anvil-graph/src/resolvers.rs:14`
- `module` `rust` - `crates/anvil-graph/src/resolvers.rs:16`
- `module` `rust_cargo` - `crates/anvil-graph/src/resolvers.rs:17`
- `module` `tsconfig` - `crates/anvil-graph/src/resolvers.rs:19`
- `class` `ResolutionContext` - `crates/anvil-graph/src/resolvers.rs:33`
- `method` `load` - `crates/anvil-graph/src/resolvers.rs:54`
- `class` `ResolvedEdge` - `crates/anvil-graph/src/resolvers.rs:79`
- `class` `EdgeTarget` - `crates/anvil-graph/src/resolvers.rs:87`
- `function` `resolve_file_edges` - `crates/anvil-graph/src/resolvers.rs:93`
- `function` `resolve_single_edge` - `crates/anvil-graph/src/resolvers.rs:253`
- `function` `pick_preferred_symbol` - `crates/anvil-graph/src/resolvers.rs:290`
- `function` `pick_symbol_with_suffix` - `crates/anvil-graph/src/resolvers.rs:323`
- `function` `resolve_angular_edge` - `crates/anvil-graph/src/resolvers/angular.rs:9`
- `function` `resolve_css_import` - `crates/anvil-graph/src/resolvers/css.rs:9`
- `function` `load_dart_packages` - `crates/anvil-graph/src/resolvers/dart.rs:13`
- `function` `resolve_dart_edge` - `crates/anvil-graph/src/resolvers/dart.rs:50`
- `class` `GodotProjectContext` - `crates/anvil-graph/src/resolvers/godot.rs:14`
- `method` `load` - `crates/anvil-graph/src/resolvers/godot.rs:22`
- `function` `resolve_godot_edge` - `crates/anvil-graph/src/resolvers/godot.rs:143`
- `function` `parse_route_key` - `crates/anvil-graph/src/resolvers/http_routes.rs:10`
- `function` `route_label` - `crates/anvil-graph/src/resolvers/http_routes.rs:17`
- `function` `materialize_exposed_routes` - `crates/anvil-graph/src/resolvers/http_routes.rs:25`
- `function` `materialize_exposed_routes_for_file` - `crates/anvil-graph/src/resolvers/http_routes.rs:37`
- `function` `resolve_calls_route_targets` - `crates/anvil-graph/src/resolvers/http_routes.rs:125`
- `function` `link_external_route_calls` - `crates/anvil-graph/src/resolvers/http_routes.rs:225`
- `class` `InfraIndex` - `crates/anvil-graph/src/resolvers/infra.rs:17`
- `method` `from_graph` - `crates/anvil-graph/src/resolvers/infra.rs:23`
- `function` `resolve_infra_edge` - `crates/anvil-graph/src/resolvers/infra.rs:62`
- `function` `load_gradle_subprojects` - `crates/anvil-graph/src/resolvers/kotlin.rs:14`
- `function` `extract_kotlin_package` - `crates/anvil-graph/src/resolvers/kotlin.rs:54`
- `function` `resolve_kotlin_edge` - `crates/anvil-graph/src/resolvers/kotlin.rs:68`
- `function` `wildcard_import_files` - `crates/anvil-graph/src/resolvers/kotlin.rs:173`
- `function` `resolve_nestjs_edge` - `crates/anvil-graph/src/resolvers/nestjs.rs:9`
- `function` `normalize_join_rel` - `crates/anvil-graph/src/resolvers/path.rs:4`
- `function` `join_normalized` - `crates/anvil-graph/src/resolvers/path.rs:15`
- `class` `Psr4Mapping` - `crates/anvil-graph/src/resolvers/php.rs:14`
- `function` `load_php_psr4` - `crates/anvil-graph/src/resolvers/php.rs:24`
- `function` `resolve_php_edge` - `crates/anvil-graph/src/resolvers/php.rs:118`
- `function` `resolve_blade_edge` - `crates/anvil-graph/src/resolvers/php.rs:147`
- `function` `resolve_python_edge` - `crates/anvil-graph/src/resolvers/python.rs:20`
- `function` `resolve_python_import` - `crates/anvil-graph/src/resolvers/python.rs:53`
- `class` `PythonModules` - `crates/anvil-graph/src/resolvers/python_modules.rs:14`
- `method` `from_graph` - `crates/anvil-graph/src/resolvers/python_modules.rs:20`
- `method` `resolve` - `crates/anvil-graph/src/resolvers/python_modules.rs:38`
- `method` `index_reexports` - `crates/anvil-graph/src/resolvers/reexports.rs:25`
- `function` `add_reexported_files` - `crates/anvil-graph/src/resolvers/reexports.rs:75`
- `function` `resolve_rust_edge` - `crates/anvil-graph/src/resolvers/rust.rs:12`
- `function` `resolve_rust_path` - `crates/anvil-graph/src/resolvers/rust.rs:33`
- `function` `load_rust_crates` - `crates/anvil-graph/src/resolvers/rust_cargo.rs:9`
- `function` `parse_package_name` - `crates/anvil-graph/src/resolvers/rust_cargo.rs:51`
- ... and 11 more exported symbols
<!-- anvil:outline:end -->

# Invariants

- An edge resolves to zero, one, or (for fan-out imports such as Kotlin `pkg.*`) several
  targets; an unresolved import is kept as an external node, an unresolved call is dropped
  unless it names a type.
- Pass 1 resolves imports first, and the files they reach become the preferred candidates for
  the file's calls in pass 2.
- HTTP routes: a `CallsRoute` matches the `route:` node of its method and path (or `ANY`).
  One that matches nothing is tried again without a leading `*` (any origin, as in a mock
  handler) and without a global prefix the graph recorded: the literal one (`/v1`), or up to two
  leading `api`/`v<n>` segments when the prefix came from a constant. Exposed routes keep the
  paths the controllers declare, so clients whose base URL carries the prefix (Retrofit) and
  clients that write it in every call both match.
- `ResolutionContext::load` only probes the tsconfig directories above the files it is given, so
  a single-file update stays cheap.

# Dependencies

`anvil-ast` for the extracted edges and language detection, `anvil-core` for edge kinds and
JSONC stripping, and the graph model's indexes (`file_hashes`, `symbol_index`,
`kotlin_packages`) for lookups.

# Related

- [extractors](../../anvil-ast/extractors/overview.md)
