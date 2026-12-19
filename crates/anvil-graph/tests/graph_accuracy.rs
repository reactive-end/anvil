//! Regression tests for realistic graph analysis findings from a multi-repo production stack:
//! receiver-typed TS/Kotlin calls (no name-collision guesses), umbrella Gradle loading, and
//! avoiding arbitrary same-package import fallbacks.

use std::fs;
use std::path::Path;

use anvil_core::config::AnvilConfig;
use anvil_graph::CodeGraphEngine;
use anvil_graph::analytics::find_god_nodes;
use anvil_graph::model::GraphEdgeKind;
use anvil_graph::resolvers::kotlin::load_gradle_subprojects;
use tempfile::TempDir;

fn write_files(root: &Path, files: &[(&str, &str)]) {
    for (rel, content) in files {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        fs::write(path, content).expect("write fixture");
    }
}

fn build(files: &[(&str, &str)]) -> (TempDir, CodeGraphEngine) {
    let dir = TempDir::new().expect("tempdir");
    write_files(dir.path(), files);
    let engine = CodeGraphEngine::build(dir.path(), AnvilConfig::default()).expect("build");
    (dir, engine)
}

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

#[test]
fn ts_chained_external_call_does_not_collide_with_imported_method_name() {
    let (_dir, engine) = build(&[
        (
            "src/ai-models.service.ts",
            "export function update() { return 'top'; }\n\
             export class AiModelsService {\n  update(id: string) {\n    return id;\n  }\n}\n",
        ),
        (
            "src/worker.service.ts",
            "import { createHash } from 'node:crypto';\n\
             import { AiModelsService, update } from './ai-models.service';\n\n\
             function sha256(value: string) {\n\
               return createHash('sha256').update(value).digest('hex');\n\
             }\n\n\
             export class WorkerService {\n\
               constructor(private readonly models: AiModelsService) {}\n\n\
               run(id: string) {\n\
                 const digest = sha256(id);\n\
                 return this.models.update(digest);\n\
               }\n\
             }\n",
        ),
    ]);

    let calls = call_targets(&engine);
    let target = "sym:src/ai-models.service.ts::AiModelsService.update".to_owned();
    let sha_edges: Vec<_> = engine
        .graph
        .edges
        .iter()
        .filter(|e| !e.is_tombstone() && e.is_resolved() && e.kind == GraphEdgeKind::Calls)
        .filter_map(|e| {
            let src = engine.graph.get_node(e.source)?;
            let tgt = engine.graph.get_node(e.target)?;
            (src.id.ends_with("::sha256") && tgt.file == "src/ai-models.service.ts")
                .then_some(tgt.id.clone())
        })
        .collect();
    assert!(
        sha_edges.is_empty(),
        "createHash().update must not reach any update symbol: {sha_edges:?}"
    );
    assert!(
        calls.contains(&("src/worker.service.ts".to_owned(), target)),
        "typed field call this.models.update must resolve: {calls:?}"
    );
}

#[test]
fn kotlin_untyped_receiver_call_does_not_collide_with_same_package_method() {
    let (_dir, engine) = build(&[
        (
            "src/main/kotlin/com/app/data/TaskRepo.kt",
            "package com.app.data\n\n\
             class DefaultTaskRepository {\n  fun cancel(id: String) {}\n}\n",
        ),
        (
            "src/test/kotlin/com/app/data/OtherTest.kt",
            "package com.app.data\n\n\
             class OtherTest {\n  fun tearDown(scopes: List<Any>) {\n    scopes.forEach { it.cancel() }\n  }\n\n\
               fun direct(repo: DefaultTaskRepository) {\n    repo.cancel(\"1\")\n  }\n}\n",
        ),
    ]);

    let target = "sym:src/main/kotlin/com/app/data/TaskRepo.kt::DefaultTaskRepository.cancel";
    let graph = &engine.graph;
    let callers: Vec<String> = graph
        .edges
        .iter()
        .filter(|e| !e.is_tombstone() && e.is_resolved() && e.kind == GraphEdgeKind::Calls)
        .filter_map(|e| {
            let src = graph.get_node(e.source)?;
            let tgt = graph.get_node(e.target)?;
            (tgt.id == target).then_some(src.id.clone())
        })
        .collect();
    assert!(
        !callers.iter().any(|id| id.ends_with("OtherTest.tearDown")),
        "it.cancel() must not resolve to DefaultTaskRepository.cancel: {callers:?}"
    );
    assert!(
        callers.iter().any(|id| id.ends_with("OtherTest.direct")),
        "typed repo.cancel() must resolve to DefaultTaskRepository.cancel: {callers:?}"
    );
}

#[test]
fn kotlin_umbrella_gradle_and_import_fallback_precision() {
    let (dir, engine) = build(&[
        ("mobile/settings.gradle.kts", "include(\":core:network\")\n"),
        (
            "mobile/core/network/src/main/kotlin/com/app/net/Alpha.kt",
            "package com.app.net\n\nclass Alpha\n",
        ),
        (
            "mobile/core/network/src/main/kotlin/com/app/net/Beta.kt",
            "package com.app.net\n\nclass Beta\n",
        ),
        (
            "mobile/app/src/main/kotlin/com/app/Main.kt",
            "package com.app\n\nimport com.app.net.MISSING_CONST\n\nfun main() {}\n",
        ),
    ]);
    let subs = load_gradle_subprojects(dir.path());
    assert!(
        subs.values().any(|p| p == "mobile/core/network"),
        "expected umbrella subproject mobile/core/network, got {subs:?}"
    );
    let impacted: Vec<String> = engine
        .blast_radius(&["mobile/core/network/src/main/kotlin/com/app/net/Alpha.kt".to_owned()], 2)
        .impacted_files
        .into_iter()
        .map(|i| i.file)
        .collect();
    assert!(
        !impacted.iter().any(|f| f.ends_with("Main.kt")),
        "missing symbol import must not link to arbitrary first file Alpha.kt: {impacted:?}"
    );
}

#[test]
fn incremental_update_removes_stale_exposes_route_and_updates_line() {
    let (dir, mut engine) = build(&[
        (
            "api/app.py",
            "from fastapi import FastAPI\napp = FastAPI()\n\n\
             @app.get('/keep')\ndef keep():\n    return {}\n\n\
             @app.get('/removed')\ndef removed():\n    return {}\n",
        ),
        ("web/client.ts", "export function load() {\n  return fetch('/keep');\n}\n"),
    ]);
    engine.save().expect("save");

    let updated = "from fastapi import FastAPI\napp = FastAPI()\n\n# shifted down\n# line 5\n\n\
                   @app.get('/keep')\ndef keep():\n    return {}\n";
    write_files(dir.path(), &[("api/app.py", updated)]);
    assert!(engine.update_file("api/app.py").expect("update_file"));

    let outline = engine.outline(Some("api/app.py"), 4000);
    let routes = &outline.files[0].routes;
    assert!(routes.iter().any(|r| r.contains("GET /keep")), "missing GET /keep: {routes:?}");
    assert!(!routes.iter().any(|r| r.contains("GET /removed")), "stale GET /removed: {routes:?}");

    let keep_line = engine
        .graph
        .edges
        .iter()
        .find(|e| {
            !e.is_tombstone()
                && e.is_resolved()
                && e.kind == GraphEdgeKind::ExposesRoute
                && engine.graph.get_node(e.source).is_some_and(|n| n.id == "route:GET /keep")
        })
        .expect("keep route edge")
        .line;
    assert_eq!(keep_line, 7, "expected updated decorator line 7");

    let impacted: Vec<String> = engine
        .blast_radius(&["api/app.py".to_owned()], 2)
        .impacted_files
        .into_iter()
        .map(|i| i.file)
        .collect();
    assert!(impacted.contains(&"web/client.ts".to_owned()), "caller lost: {impacted:?}");

    // Also verify batch incremental update drops a newly removed route.
    let updated2 = "from fastapi import FastAPI\napp = FastAPI()\n";
    write_files(dir.path(), &[("api/app.py", updated2)]);
    engine.update_incremental().expect("update_incremental");
    let routes2 = &engine.outline(Some("api/app.py"), 4000).files[0].routes;
    assert!(routes2.is_empty(), "expected no routes after removal, got {routes2:?}");
}

#[test]
fn jsx_attributes_to_enclosing_component_and_god_nodes_deduplicate_resolved_neighbors() {
    let (_dir, engine) = build(&[
        (
            "web/Button.tsx",
            "export function Button(props: { variant?: string; size?: string; onClick?: () => void }) {\n\
               return <button>{props.variant}</button>;\n\
             }\n",
        ),
        ("web/OrdersPage.tsx", "export function OrdersPage() { return <div>Orders</div>; }\n"),
        (
            "web/App.tsx",
            "import { Button } from './Button';\n\
             import { OrdersPage } from './OrdersPage';\n\n\
             export function ProtectedRoutes() {\n\
               return <div><OrdersPage /><Button variant=\"a\" size=\"b\" onClick={() => {}} /></div>;\n\
             }\n",
        ),
        (
            "api/order.dto.ts",
            "export class OrderDto {\n\
               @IsString() @IsOptional() @MaxLength(10) a!: string;\n\
               @IsString() @IsOptional() @MaxLength(10) b!: string;\n\
             }\n",
        ),
        (
            "api/order.spec.ts",
            "import { OrderDto } from './order.dto';\n\
             export function make() { return [new OrderDto(), new OrderDto(), new OrderDto()]; }\n",
        ),
    ]);

    let explained = engine.explain("sym:web/App.tsx::ProtectedRoutes").expect("explain");
    assert!(
        explained.outgoing.iter().any(|e| e.node_id == "sym:web/OrdersPage.tsx::OrdersPage"),
        "ProtectedRoutes must link to <OrdersPage />: {:?}",
        explained.outgoing
    );

    let gods = find_god_nodes(&engine.graph, 20);
    let button = gods.iter().find(|g| g.label == "Button").expect("Button in god nodes");
    assert_eq!(button.in_degree, 1, "expected 1 unique caller for Button, got {button:?}");
    assert!(
        !gods.iter().any(|g| g.file.ends_with(".spec.ts")),
        "test files must be excluded from god nodes: {gods:?}"
    );
    assert!(
        !gods.iter().any(|g| g.file == "api/order.dto.ts" && g.out_degree > 0),
        "external decorators must not inflate dto out_degree: {gods:?}"
    );
}

#[test]
fn fetch_without_options_defaults_to_get_and_not_post() {
    let (_dir, engine) = build(&[
        ("api/main.ts", "async function bootstrap(app: any) {\n  app.setGlobalPrefix('v1');\n}\n"),
        (
            "api/assets.controller.ts",
            "import { Controller, Get, Post } from '@nestjs/common';\n\n\
             @Controller('asset-types')\nexport class AssetsController {\n\
               @Get()\n  list() { return []; }\n\
               @Post()\n  create() { return {}; }\n\
             }\n",
        ),
        ("web/catalog.ts", "export function load() {\n  return fetch('/v1/asset-types');\n}\n"),
    ]);
    let routes: Vec<String> = engine
        .graph
        .edges
        .iter()
        .filter(|e| !e.is_tombstone() && e.is_resolved() && e.kind == GraphEdgeKind::CallsRoute)
        .filter_map(|e| {
            let src = engine.graph.get_node(e.source)?;
            (src.file == "web/catalog.ts").then(|| engine.graph.edge_target_label(e).to_owned())
        })
        .collect();
    assert_eq!(routes, vec!["GET /asset-types".to_owned()]);
}

#[test]
fn python_httpx_base_url_wrapper_links_to_nestjs_controller() {
    let (_dir, engine) = build(&[
        ("api/main.ts", "async function bootstrap(app: any) {\n  app.setGlobalPrefix('v1');\n}\n"),
        (
            "api/worker.controller.ts",
            "import { Controller, Post } from '@nestjs/common';\n\n\
             @Controller('analytics/worker/jobs/:jobId')\n\
             export class AnalyticsWorkerController {\n\
               @Post('cases')\n  saveCase() { return {}; }\n\
             }\n",
        ),
        (
            "worker/backend.py",
            r#"import httpx

RUTA_TRABAJOS = '/v1/analytics/worker/jobs'

class BackendCliente:
    def __init__(self, base_url: str, job_id: str):
        self._http = httpx.Client(base_url=f"{base_url}{RUTA_TRABAJOS}/{job_id}")

    def guardar_caso(self, cuerpo: dict):
        return self._pedir('POST', '/cases', cuerpo)

    def _pedir(self, metodo: str, ruta: str, cuerpo: dict | None = None):
        return self._http.request(metodo, ruta, json=cuerpo)
"#,
        ),
    ]);
    let impacted: Vec<String> = engine
        .blast_radius(&["api/worker.controller.ts".to_owned()], 2)
        .impacted_files
        .into_iter()
        .map(|i| i.file)
        .collect();
    let route_edges: Vec<String> = engine
        .graph
        .edges
        .iter()
        .filter(|e| {
            !e.is_tombstone()
                && matches!(e.kind, GraphEdgeKind::CallsRoute | GraphEdgeKind::ExposesRoute)
        })
        .map(|e| {
            format!(
                "{:?}: {:?} -> {}",
                e.kind,
                engine.graph.get_node(e.source).map(|n| &n.id),
                engine.graph.edge_target_label(e)
            )
        })
        .collect();
    assert!(
        impacted.contains(&"worker/backend.py".to_owned()),
        "NestJS worker controller change must impact worker/backend.py: {impacted:?}; routes: {route_edges:?}"
    );
}

#[test]
fn websocket_gateway_links_to_socketio_client_and_explain_accepts_route_label() {
    let (_dir, engine) = build(&[
        (
            "api/realtime.gateway.ts",
            "@WebSocketGateway({ namespace: '/stream' })\n\
             export class RealtimeGateway {}\n",
        ),
        (
            "web/useFleetStream.ts",
            "import { io } from 'socket.io-client';\n\
             const API_ORIGIN = 'https://api.example.com';\n\
             export function useFleetStream() {\n\
               return io(`${API_ORIGIN}/stream`);\n\
             }\n",
        ),
        (
            "api/tasks.controller.ts",
            "@Controller('tasks')\nexport class TasksController {\n\
               @Get(':id/route')\n  route() { return null; }\n\
             }\n",
        ),
    ]);
    let impacted: Vec<String> = engine
        .blast_radius(&["api/realtime.gateway.ts".to_owned()], 2)
        .impacted_files
        .into_iter()
        .map(|i| i.file)
        .collect();
    assert!(
        impacted.contains(&"web/useFleetStream.ts".to_owned()),
        "WebSocketGateway must impact Socket.IO client: {impacted:?}"
    );
    let explained = engine.explain("GET /tasks/:param/route").expect("explain accepts route label");
    assert_eq!(explained.node.id, "route:GET /tasks/:param/route");
}

#[test]
fn nestjs_custom_providers_spreads_dynamic_imports_and_guards_link() {
    let (_dir, engine) = build(&[
        ("api/at.guard.ts", "export class AtGuard {}\n"),
        ("api/api-key.guard.ts", "export class ApiKeyGuard {}\n"),
        ("api/order.entity.ts", "export class OrderEntity {}\n"),
        ("api/pg.repo.ts", "export class PgOperationsRepository {}\n"),
        (
            "api/ops.providers.ts",
            "import { PgOperationsRepository } from './pg.repo';\n\
             export const operationsProviders = [\n\
               { provide: 'OPS', useClass: PgOperationsRepository },\n\
             ];\n",
        ),
        (
            "api/app.module.ts",
            "import { AtGuard } from './at.guard';\n\
             import { ApiKeyGuard } from './api-key.guard';\n\
             import { OrderEntity } from './order.entity';\n\
             import { operationsProviders } from './ops.providers';\n\n\
             @Module({\n\
               imports: [TypeOrmModule.forFeature([OrderEntity])],\n\
               providers: [{ provide: 'APP_GUARD', useClass: AtGuard }, ...operationsProviders],\n\
             })\n\
             @UseGuards(ApiKeyGuard)\n\
             export class AppModule {}\n",
        ),
    ]);
    let explained = engine.explain("api/app.module.ts").expect("explain app.module.ts");
    let outgoing: Vec<(&str, GraphEdgeKind)> =
        explained.outgoing.iter().map(|e| (e.node_id.as_str(), e.kind)).collect();
    assert!(
        outgoing.contains(&("sym:api/at.guard.ts::AtGuard", GraphEdgeKind::Provides)),
        "missing useClass Provides: {outgoing:?}"
    );
    assert!(
        outgoing
            .contains(&("sym:api/ops.providers.ts::operationsProviders", GraphEdgeKind::Provides)),
        "missing spread Provides: {outgoing:?}"
    );
    assert!(
        outgoing.contains(&("sym:api/order.entity.ts::OrderEntity", GraphEdgeKind::Imports)),
        "missing forFeature Imports: {outgoing:?}"
    );
    assert!(
        outgoing.contains(&("sym:api/api-key.guard.ts::ApiKeyGuard", GraphEdgeKind::Calls)),
        "missing UseGuards Calls: {outgoing:?}"
    );
    let prov = engine.explain("api/ops.providers.ts").expect("explain ops.providers.ts");
    assert!(
        prov.outgoing.iter().any(|e| {
            e.node_id == "sym:api/pg.repo.ts::PgOperationsRepository"
                && e.kind == GraphEdgeKind::Provides
        }),
        "missing provider array useClass: {:?}",
        prov.outgoing
    );
}
