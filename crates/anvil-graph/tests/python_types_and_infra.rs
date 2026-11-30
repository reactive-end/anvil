//! A project laid out like a multi-service voice assistant: several Python source trees imported
//! through `PYTHONPATH`, calls through typed attributes and factories, Terraform modules, and
//! the scripts that run them. Each test names a question the graph must answer from structure.

use std::fs;
use std::path::Path;

use anvil_core::config::AnvilConfig;
use anvil_graph::CodeGraphEngine;
use tempfile::TempDir;

const LLM: &str = r#"
class Sentence:
    pass


class _BaseLLM:
    def reset(self):
        pass

    def stream_sentences(self, text):
        return Sentence()


class BedrockLLM(_BaseLLM):
    pass


class OpenAICompatLLM(_BaseLLM):
    pass


def build_llm(cfg):
    if cfg["provider"] == "bedrock":
        return BedrockLLM()
    return OpenAICompatLLM()
"#;

const ORCHESTRATOR: &str = r#"
from llm_local.llm import build_llm
from voz.turno import DetectorTurno


class Orchestrator:
    def __init__(self, cfg):
        self.llm = build_llm(cfg)
        self.detector: DetectorTurno = DetectorTurno()

    def respond(self, text):
        for sentence in self.llm.stream_sentences(text):
            self.detector.procesa(sentence)
        self._log()

    def _log(self):
        pass

    def warm(self, loop):
        loop.run_in_executor(None, self.llm.reset)
"#;

const APP: &str = r#"
from core.orchestrator import Orchestrator

orch = Orchestrator({})


def reset():
    orch.llm.reset()


def recv(track):
    track.recv()
"#;

const TURNO: &str = r#"
class DetectorTurno:
    def procesa(self, bloque):
        return self._rechaza(bloque)

    def _rechaza(self, bloque):
        return False
"#;

const TEST_TURNO: &str = r#"
from voz.turno import DetectorTurno


def test_procesa():
    DetectorTurno().procesa(b"")
"#;

const ENV_MAIN: &str = r#"
module "server" {
  source        = "../../../modules/server"
  instance_type = var.instance_type
}

resource "aws_route53_record" "llm" {
  records = [module.server.private_ip]
}
"#;

const ENV_VARS: &str = "variable \"instance_type\" {\n  default = \"g6.4xlarge\"\n}\n";

const SERVER: &str = r#"
resource "aws_instance" "this" {
  instance_type = var.instance_type
}

output "private_ip" {
  value = aws_instance.this.private_ip
}
"#;

const TF_SH: &str = r#"#!/usr/bin/env bash
RAIZ="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
case "$1" in
  *) cd "$RAIZ/terraform/envs/dev/$1"; exec terraform "$@" ;;
esac
"#;

fn project() -> (TempDir, CodeGraphEngine) {
    let dir = TempDir::new().expect("tempdir");
    let files = [
        ("code/llm-local/llm_local/llm.py", LLM),
        ("code/orquestador/core/orchestrator.py", ORCHESTRATOR),
        ("code/orquestador/server/app.py", APP),
        ("code/voz-local/voz/turno.py", TURNO),
        ("code/voz-local/pruebas/test_turno.py", TEST_TURNO),
        ("terraform/envs/dev/llm/main.tf", ENV_MAIN),
        ("terraform/envs/dev/llm/variables.tf", ENV_VARS),
        ("terraform/modules/server/main.tf", SERVER),
        ("scripts/tf.sh", TF_SH),
    ];
    write(dir.path(), &files);
    let engine = CodeGraphEngine::build(dir.path(), AnvilConfig::default()).expect("build");
    (dir, engine)
}

fn write(root: &Path, files: &[(&str, &str)]) {
    for (rel, content) in files {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        fs::write(path, content).expect("write fixture");
    }
}

/// `(member, target)` of every outgoing edge `explain` reports for `node`.
fn outgoing(engine: &CodeGraphEngine, node: &str) -> Vec<(String, String)> {
    let explained = engine.explain(node).unwrap_or_else(|| panic!("{node} not in graph"));
    explained.outgoing.into_iter().map(|e| (e.via.unwrap_or_default(), e.node_id)).collect()
}

fn impacted(engine: &CodeGraphEngine, changed: &str) -> (Vec<String>, Vec<String>) {
    let report = engine.blast_radius(&[changed.to_owned()], 2);
    let files = report.impacted_files.into_iter().map(|i| i.file).collect();
    (files, report.related_tests)
}

#[test]
fn imports_reach_sibling_source_trees_through_their_pythonpath_root() {
    let (_dir, engine) = project();
    let (files, tests) = impacted(&engine, "code/voz-local/voz/turno.py");
    assert!(files.contains(&"code/orquestador/core/orchestrator.py".to_owned()), "{files:?}");
    assert!(files.contains(&"code/orquestador/server/app.py".to_owned()), "{files:?}");
    assert!(tests.iter().any(|t| t.ends_with("test_turno.py")), "{tests:?}");
}

#[test]
fn calls_through_typed_attributes_and_factories_land_on_the_method() {
    let (_dir, engine) = project();
    let calls = outgoing(&engine, "code/orquestador/core/orchestrator.py");
    let llm = "code/llm-local/llm_local/llm.py";
    let turno = "code/voz-local/voz/turno.py";
    for (via, target) in [
        ("Orchestrator.__init__", format!("sym:{llm}::build_llm")),
        ("Orchestrator.respond", format!("sym:{llm}::_BaseLLM.stream_sentences")),
        ("Orchestrator.respond", format!("sym:{turno}::DetectorTurno.procesa")),
        ("Orchestrator.warm", format!("sym:{llm}::_BaseLLM.reset")),
    ] {
        assert!(calls.contains(&(via.to_owned(), target.clone())), "{via} -> {target}: {calls:?}");
    }
    assert!(
        !calls.iter().any(|(via, t)| !via.is_empty() && t.ends_with("::Orchestrator._log")),
        "calls inside the file are not dependencies of it"
    );
}

#[test]
fn module_level_instances_resolve_and_unknown_receivers_never_guess() {
    let (_dir, engine) = project();
    let calls = outgoing(&engine, "code/orquestador/server/app.py");
    let reset = "sym:code/llm-local/llm_local/llm.py::_BaseLLM.reset".to_owned();
    assert!(calls.contains(&("reset".to_owned(), reset)), "{calls:?}");
    assert!(
        !calls.iter().any(|(via, t)| via == "recv" && t.starts_with("sym:")),
        "`track.recv()` has no known type: {calls:?}"
    );
    assert!(
        !calls.iter().any(|(via, t)| via == "reset" && t.ends_with("app.py::reset")),
        "`orch.llm.reset()` is not the module's own `reset`: {calls:?}"
    );
}

#[test]
fn terraform_modules_and_the_scripts_that_run_them_are_connected() {
    let (_dir, engine) = project();
    let (files, _) = impacted(&engine, "terraform/modules/server/main.tf");
    assert!(files.contains(&"terraform/envs/dev/llm/main.tf".to_owned()), "{files:?}");
    let env = outgoing(&engine, "terraform/envs/dev/llm/main.tf");
    assert!(
        env.contains(&(
            "module.server".to_owned(),
            "file:terraform/modules/server/main.tf".to_owned()
        )),
        "{env:?}"
    );
    assert!(
        env.contains(&(
            "module.server".to_owned(),
            "sym:terraform/envs/dev/llm/variables.tf::var.instance_type".to_owned()
        )),
        "{env:?}"
    );
    let (by_env, _) = impacted(&engine, "terraform/envs/dev/llm/main.tf");
    assert!(by_env.contains(&"scripts/tf.sh".to_owned()), "{by_env:?}");
}

#[test]
fn outlines_list_private_members_and_typed_attributes_of_small_files() {
    let (_dir, engine) = project();
    let outline = engine.outline(Some("code/orquestador/core/orchestrator.py"), 4000);
    let names: Vec<String> =
        outline.files.iter().flat_map(|f| f.symbols.iter().map(|s| s.name.clone())).collect();
    for expected in ["Orchestrator", "__init__", "respond", "_log", "llm", "detector"] {
        assert!(names.iter().any(|n| n == expected), "{expected} missing: {names:?}");
    }
}

#[test]
fn natural_language_search_prefers_the_implementation_over_its_tests() {
    let (_dir, engine) = project();
    let hits = engine.query("dónde se procesa el turno", 5);
    let first = hits.first().expect("a hit");
    assert!(first.file == "code/voz-local/voz/turno.py", "{hits:?}");
}
