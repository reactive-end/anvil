//! Links between the parts of a TypeScript service stack the graph used to miss: client calls to
//! routes a NestJS server serves under a global prefix, calls made through an injected interface,
//! `new X(...)`, and calls to a function a module re-exports.

use std::fs;
use std::path::Path;

use anvil_core::config::AnvilConfig;
use anvil_graph::CodeGraphEngine;
use anvil_graph::model::GraphEdgeKind;
use tempfile::TempDir;

fn build(files: &[(&str, &str)]) -> (TempDir, CodeGraphEngine) {
    let dir = TempDir::new().expect("tempdir");
    write_files(dir.path(), files);
    let engine = CodeGraphEngine::build(dir.path(), AnvilConfig::default()).expect("build");
    (dir, engine)
}

fn write_files(root: &Path, files: &[(&str, &str)]) {
    for (rel, content) in files {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        fs::write(path, content).expect("write fixture");
    }
}

/// `(source file, target label)` of every resolved edge of `kind`.
fn resolved_edges(engine: &CodeGraphEngine, kind: GraphEdgeKind) -> Vec<(String, String)> {
    let graph = &engine.graph;
    graph
        .edges
        .iter()
        .filter(|e| !e.is_tombstone() && e.is_resolved() && e.kind == kind)
        .filter_map(|e| {
            let source = graph.get_node(e.source)?;
            Some((source.file.clone(), graph.edge_target_label(e).to_owned()))
        })
        .collect()
}

fn impacted_by(engine: &CodeGraphEngine, changed: &str) -> Vec<String> {
    engine
        .blast_radius(&[changed.to_owned()], 2)
        .impacted_files
        .into_iter()
        .map(|impact| impact.file)
        .collect()
}

const NEST_CONTROLLER: &str = "import { Controller, Get, Post } from '@nestjs/common';\n\n\
@Controller('tasks')\nexport class TasksController {\n  @Get()\n  list() {\n    return [];\n  }\n\n\
  @Get(':id/route')\n  route() {\n    return null;\n  }\n\n  @Post(':id/finish')\n  finish() {\n    return null;\n  }\n}\n";

#[test]
fn client_calls_reach_routes_served_under_a_global_prefix() {
    let (_dir, engine) = build(&[
        ("api/src/constants.ts", "export const API_PREFIX = 'v1';\n"),
        (
            "api/src/main.ts",
            "import { NestFactory } from '@nestjs/core';\nimport { API_PREFIX } from './constants';\n\n\
async function bootstrap() {\n  const app = await NestFactory.create({});\n  app.setGlobalPrefix(API_PREFIX);\n  await app.listen(3000);\n}\nbootstrap();\n",
        ),
        ("api/src/tasks.controller.ts", NEST_CONTROLLER),
        (
            "web/src/base.ts",
            "export function apiUrl(path: string): string {\n  return `https://api.example.com${path}`;\n}\n",
        ),
        (
            "web/src/tasks.ts",
            "import { apiUrl } from './base';\n\nexport async function routeOf(id: string) {\n  return fetchWithAuth(apiUrl(`/v1/tasks/${id}/route`));\n}\n\n\
export async function finish(id: string) {\n  return fetch(apiUrl(`/v1/tasks/${id}/finish`), { method: 'POST' });\n}\n\n\
declare function fetchWithAuth(url: string): Promise<Response>;\n",
        ),
        (
            "web/src/list.ts",
            "import { client } from './client';\n\nexport async function list() {\n  return client.GET('/tasks');\n}\n",
        ),
        ("web/src/client.ts", "export const client: any = {};\n"),
        (
            "web/src/mocks.ts",
            "import { http } from 'msw';\n\nexport const handlers = [http.get('*/v1/tasks', () => null)];\n",
        ),
    ]);

    let calls = resolved_edges(&engine, GraphEdgeKind::CallsRoute);
    for (file, route) in [
        ("web/src/tasks.ts", "GET /tasks/:param/route"),
        ("web/src/tasks.ts", "POST /tasks/:param/finish"),
        ("web/src/list.ts", "GET /tasks"),
        ("web/src/mocks.ts", "GET /tasks"),
    ] {
        assert!(
            calls.contains(&(file.to_owned(), route.to_owned())),
            "{file} should call {route}; resolved route calls: {calls:?}"
        );
    }

    let impacted = impacted_by(&engine, "api/src/tasks.controller.ts");
    assert!(impacted.contains(&"web/src/tasks.ts".to_owned()), "impacted: {impacted:?}");
}

#[test]
fn a_literal_global_prefix_is_taken_off_only_where_it_leads_the_path() {
    let (_dir, engine) = build(&[
        (
            "api/main.ts",
            "async function bootstrap(app: any) {\n  app.setGlobalPrefix('backoffice');\n}\n",
        ),
        ("api/tasks.controller.ts", NEST_CONTROLLER),
        (
            "web/calls.ts",
            "export async function a() {\n  return fetch('/backoffice/tasks');\n}\n\n\
export async function b() {\n  return fetch('/v1/tasks');\n}\n",
        ),
    ]);

    let calls = resolved_edges(&engine, GraphEdgeKind::CallsRoute);
    let to_tasks: Vec<_> = calls.iter().filter(|(file, _)| file == "web/calls.ts").collect();
    assert_eq!(
        to_tasks,
        vec![&("web/calls.ts".to_owned(), "GET /tasks".to_owned())],
        "only `/backoffice/tasks` is served by the controller"
    );
}

/// `(source file, target node id)` of every resolved call.
fn call_targets(engine: &CodeGraphEngine) -> Vec<(String, String)> {
    let graph = &engine.graph;
    graph
        .edges
        .iter()
        .filter(|e| !e.is_tombstone() && e.is_resolved() && e.kind == GraphEdgeKind::Calls)
        .filter_map(|e| {
            let source = graph.get_node(e.source)?;
            let target = graph.get_node(e.target)?;
            Some((source.file.clone(), target.id.clone()))
        })
        .collect()
}

const REPOSITORY_INTERFACE: &str = "export const OPERATIONS_REPOSITORY = 'OPERATIONS_REPOSITORY';\n\n\
export interface IOperationsRepository {\n  setSiteGroup(ids: string[], siteGroupId: string | null): Promise<void>;\n  listOrders(tenantId: string): Promise<string[]>;\n}\n";

fn repository_stack() -> Vec<(&'static str, &'static str)> {
    vec![
        ("src/ioperations.repository.ts", REPOSITORY_INTERFACE),
        (
            "src/pgoperations.repository.ts",
            "import { IOperationsRepository } from './ioperations.repository';\n\n\
export class PgOperationsRepository implements IOperationsRepository {\n  async setSiteGroup(ids: string[], siteGroupId: string | null): Promise<void> {}\n\n\
  async listOrders(tenantId: string): Promise<string[]> {\n    return [];\n  }\n}\n",
        ),
        (
            "src/memory-operations.repository.ts",
            "import { IOperationsRepository } from './ioperations.repository';\n\n\
export class MemoryOperationsRepository implements IOperationsRepository {\n  async setSiteGroup(ids: string[], siteGroupId: string | null): Promise<void> {}\n\n\
  async listOrders(tenantId: string): Promise<string[]> {\n    return [];\n  }\n}\n",
        ),
        (
            "src/site-groups.service.ts",
            "import { Inject, Injectable } from '@nestjs/common';\n\
import { IOperationsRepository, OPERATIONS_REPOSITORY } from './ioperations.repository';\n\n\
@Injectable()\nexport class SiteGroupsService {\n  constructor(@Inject(OPERATIONS_REPOSITORY) private readonly repo: IOperationsRepository) {}\n\n\
  async group(ids: string[]) {\n    await this.repo.setSiteGroup(ids, null);\n  }\n}\n",
        ),
        (
            "src/report.ts",
            "import type { IOperationsRepository } from './ioperations.repository';\n\n\
export function report(repo: IOperationsRepository) {\n  return repo.listOrders('t1');\n}\n",
        ),
    ]
}

#[test]
fn calls_through_an_interface_reach_the_member_it_declares() {
    let (_dir, engine) = build(&repository_stack());
    let calls = call_targets(&engine);
    for (file, target) in [
        (
            "src/site-groups.service.ts",
            "sym:src/ioperations.repository.ts::IOperationsRepository.setSiteGroup",
        ),
        ("src/report.ts", "sym:src/ioperations.repository.ts::IOperationsRepository.listOrders"),
    ] {
        assert!(
            calls.contains(&(file.to_owned(), target.to_owned())),
            "{file} should call {target}; resolved calls: {calls:?}"
        );
    }
}

#[test]
fn changing_an_implementation_impacts_the_users_of_its_interface_only() {
    let (_dir, engine) = build(&repository_stack());

    let impacted = impacted_by(&engine, "src/pgoperations.repository.ts");
    assert!(impacted.contains(&"src/site-groups.service.ts".to_owned()), "impacted: {impacted:?}");
    assert!(impacted.contains(&"src/report.ts".to_owned()), "impacted: {impacted:?}");
    assert!(
        !impacted.contains(&"src/memory-operations.repository.ts".to_owned()),
        "another implementation of the interface did not change: {impacted:?}"
    );

    let from_interface = impacted_by(&engine, "src/ioperations.repository.ts");
    for implementation in ["src/pgoperations.repository.ts", "src/memory-operations.repository.ts"]
    {
        assert!(
            from_interface.contains(&implementation.to_owned()),
            "impacted: {from_interface:?}"
        );
    }
}

#[test]
fn constructing_a_class_links_to_it() {
    let (_dir, engine) = build(&[
        (
            "src/analytics-reports.service.ts",
            "export class AnalyticsReportsService {\n  constructor(private readonly repo: unknown) {}\n\n  list() {\n    return [];\n  }\n}\n",
        ),
        (
            "src/analytics-reports.service.spec.ts",
            "import { AnalyticsReportsService } from './analytics-reports.service';\n\n\
describe('AnalyticsReportsService', () => {\n  it('lists', () => {\n    const service = new AnalyticsReportsService({} as never);\n    expect(service.list()).toEqual([]);\n  });\n});\n",
        ),
        (
            "src/factory.ts",
            "import { AnalyticsReportsService } from './analytics-reports.service';\n\n\
export function build() {\n  const when = new Date();\n  return new AnalyticsReportsService(when);\n}\n",
        ),
    ]);
    let calls = call_targets(&engine);
    let class = "sym:src/analytics-reports.service.ts::AnalyticsReportsService".to_owned();
    for file in ["src/analytics-reports.service.spec.ts", "src/factory.ts"] {
        assert!(
            calls.contains(&(file.to_owned(), class.clone())),
            "{file} builds the service; resolved calls: {calls:?}"
        );
    }
}

#[test]
fn calls_to_a_re_exported_function_reach_its_definition_in_full_and_incremental_builds() {
    let consumer = "import { apiUrl } from './client';\nimport { formatDate } from './lib';\n\n\
export async function load(day: Date) {\n  return fetchWithAuth(apiUrl('/asset-types'), formatDate(day));\n}\n\n\
declare function fetchWithAuth(url: string, label: string): Promise<Response>;\n";
    let (dir, mut engine) = build(&[
        ("src/base.ts", "export function apiUrl(path: string): string {\n  return path;\n}\n"),
        (
            "src/client.ts",
            "import { apiUrl } from './base';\n\nexport { apiUrl };\nexport const client = { baseUrl: apiUrl('/v1') };\n",
        ),
        (
            "src/lib/helpers.ts",
            "export function formatDate(day: Date): string {\n  return day.toISOString();\n}\n",
        ),
        ("src/lib/index.ts", "export * from './helpers';\n"),
        ("src/use.ts", consumer),
    ]);
    let expected = [
        ("src/use.ts".to_owned(), "sym:src/base.ts::apiUrl".to_owned()),
        ("src/use.ts".to_owned(), "sym:src/lib/helpers.ts::formatDate".to_owned()),
    ];
    let calls = call_targets(&engine);
    for call in &expected {
        assert!(calls.contains(call), "missing {call:?}; resolved calls: {calls:?}");
    }

    write_files(
        dir.path(),
        &[("src/use.ts", &format!("{consumer}\nexport const ready = true;\n"))],
    );
    assert!(engine.update_file("src/use.ts").expect("update"));
    let calls = call_targets(&engine);
    for call in &expected {
        assert!(
            calls.contains(call),
            "missing {call:?} after an update; resolved calls: {calls:?}"
        );
    }
}
