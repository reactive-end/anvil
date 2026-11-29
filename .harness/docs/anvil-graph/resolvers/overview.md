---
type: Code Module
title: resolvers
description: "14 source files, 51 exported symbols."
status: draft
generated:
  by: anvil/0.6.0
  at: "2026-11-29T23:42:12.612Z"
x-anvil-paths:
  - crates/anvil-graph/src/resolvers/**
  - crates/anvil-graph/src/resolvers.rs
x-anvil-synced-commit: db88ea78dc1b
---
# resolvers

## Purpose

14 source files, 51 exported symbols.

## Responsibilities

_What this module is responsible for, and what it is not._

## Public interface

<!-- anvil:outline:start -->
- `module` `angular` - `crates/anvil-graph/src/resolvers.rs:3`
- `module` `css` - `crates/anvil-graph/src/resolvers.rs:4`
- `module` `dart` - `crates/anvil-graph/src/resolvers.rs:5`
- `module` `godot` - `crates/anvil-graph/src/resolvers.rs:6`
- `module` `http_routes` - `crates/anvil-graph/src/resolvers.rs:7`
- `module` `kotlin` - `crates/anvil-graph/src/resolvers.rs:8`
- `module` `nestjs` - `crates/anvil-graph/src/resolvers.rs:9`
- `module` `php` - `crates/anvil-graph/src/resolvers.rs:11`
- `module` `python` - `crates/anvil-graph/src/resolvers.rs:12`
- `module` `rust` - `crates/anvil-graph/src/resolvers.rs:13`
- `module` `rust_cargo` - `crates/anvil-graph/src/resolvers.rs:14`
- `module` `tsconfig` - `crates/anvil-graph/src/resolvers.rs:15`
- `class` `ResolutionContext` - `crates/anvil-graph/src/resolvers.rs:28`
- `method` `load` - `crates/anvil-graph/src/resolvers.rs:39`
- `class` `ResolvedEdge` - `crates/anvil-graph/src/resolvers.rs:52`
- `class` `EdgeTarget` - `crates/anvil-graph/src/resolvers.rs:60`
- `function` `resolve_file_edges` - `crates/anvil-graph/src/resolvers.rs:66`
- `function` `resolve_single_edge` - `crates/anvil-graph/src/resolvers.rs:187`
- `function` `pick_preferred_symbol` - `crates/anvil-graph/src/resolvers.rs:218`
- `function` `resolve_angular_edge` - `crates/anvil-graph/src/resolvers/angular.rs:9`
- `function` `resolve_css_import` - `crates/anvil-graph/src/resolvers/css.rs:9`
- `function` `load_dart_packages` - `crates/anvil-graph/src/resolvers/dart.rs:13`
- `function` `resolve_dart_edge` - `crates/anvil-graph/src/resolvers/dart.rs:50`
- `class` `GodotProjectContext` - `crates/anvil-graph/src/resolvers/godot.rs:14`
- `method` `load` - `crates/anvil-graph/src/resolvers/godot.rs:22`
- `function` `resolve_godot_edge` - `crates/anvil-graph/src/resolvers/godot.rs:143`
- `function` `parse_route_key` - `crates/anvil-graph/src/resolvers/http_routes.rs:9`
- `function` `route_label` - `crates/anvil-graph/src/resolvers/http_routes.rs:16`
- `function` `materialize_exposed_routes` - `crates/anvil-graph/src/resolvers/http_routes.rs:21`
- `function` `materialize_exposed_routes_for_file` - `crates/anvil-graph/src/resolvers/http_routes.rs:33`
- `function` `resolve_calls_route_targets` - `crates/anvil-graph/src/resolvers/http_routes.rs:109`
- `function` `link_external_route_calls` - `crates/anvil-graph/src/resolvers/http_routes.rs:141`
- `function` `load_gradle_subprojects` - `crates/anvil-graph/src/resolvers/kotlin.rs:13`
- `function` `extract_kotlin_package` - `crates/anvil-graph/src/resolvers/kotlin.rs:31`
- `function` `resolve_kotlin_edge` - `crates/anvil-graph/src/resolvers/kotlin.rs:45`
- `function` `resolve_nestjs_edge` - `crates/anvil-graph/src/resolvers/nestjs.rs:9`
- `function` `normalize_join_rel` - `crates/anvil-graph/src/resolvers/path.rs:4`
- `function` `join_normalized` - `crates/anvil-graph/src/resolvers/path.rs:15`
- `class` `Psr4Mapping` - `crates/anvil-graph/src/resolvers/php.rs:14`
- `function` `load_php_psr4` - `crates/anvil-graph/src/resolvers/php.rs:24`
- `function` `resolve_php_edge` - `crates/anvil-graph/src/resolvers/php.rs:118`
- `function` `resolve_blade_edge` - `crates/anvil-graph/src/resolvers/php.rs:147`
- `function` `resolve_python_edge` - `crates/anvil-graph/src/resolvers/python.rs:9`
- `function` `resolve_python_import` - `crates/anvil-graph/src/resolvers/python.rs:32`
- `function` `resolve_rust_edge` - `crates/anvil-graph/src/resolvers/rust.rs:12`
- `function` `load_rust_crates` - `crates/anvil-graph/src/resolvers/rust_cargo.rs:9`
- `function` `parse_package_name` - `crates/anvil-graph/src/resolvers/rust_cargo.rs:51`
- `class` `TsConfigRules` - `crates/anvil-graph/src/resolvers/tsconfig.rs:44`
- `method` `load` - `crates/anvil-graph/src/resolvers/tsconfig.rs:82`
- `function` `resolve_ts_edge` - `crates/anvil-graph/src/resolvers/tsconfig.rs:199`
- `function` `resolve_module_specifier` - `crates/anvil-graph/src/resolvers/tsconfig.rs:228`
<!-- anvil:outline:end -->

## Invariants

_What must always hold, and what callers rely on._

## Dependencies

_What this module needs from the rest of the system, and why._

## Related

_Neighbouring modules and concepts, as links._
