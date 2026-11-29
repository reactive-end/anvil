use anvil_codemode::{CodeModePolicy, ToolDispatcher, execute_script};
use anyhow::{Result, bail};
use serde_json::{Value, json};

struct MockDispatcher {
    records: Vec<Value>,
}

impl ToolDispatcher for MockDispatcher {
    fn call(&mut self, name: &str, args: Value) -> Result<Value> {
        match name {
            "list_items" => Ok(json!(self.records)),
            "inspect_item" => {
                let id = args.get("id").and_then(Value::as_u64).unwrap_or(0);
                Ok(json!({ "id": id, "detail": format!("detail-payload-for-{id}-verbose-text") }))
            }
            other => bail!("unexpected tool: {other}"),
        }
    }
}

#[test]
fn executes_multistep_filtering_and_tracks_tokens_saved() {
    let records = (0..40)
        .map(|i| json!({ "id": i, "blocked": i % 10 == 0, "padding": "x".repeat(40) }))
        .collect();
    let mut disp = MockDispatcher { records };
    let script = r#"
        const rows = anvil.list_items({});
        const blocked = rows.filter(r => r.blocked);
        return blocked.map(r => anvil.inspect_item({ id: r.id }).id);
    "#;
    let res = execute_script(
        script,
        &["list_items", "inspect_item"],
        &mut disp,
        &CodeModePolicy::default(),
    )
    .unwrap();
    assert_eq!(res.value, json!([0, 10, 20, 30]));
    assert_eq!(res.calls_executed, 5);
    assert!(res.intermediate_bytes > res.output_bytes);
    assert!(res.estimated_tokens_saved > 100);
}

#[test]
fn enforces_loop_call_output_and_allowlist_limits() {
    let mut disp = MockDispatcher { records: vec![] };
    let loop_err = execute_script(
        "while (true) {}",
        &["list_items"],
        &mut disp,
        &CodeModePolicy { max_loop_iterations: 500, ..Default::default() },
    );
    assert!(loop_err.is_err());

    let call_err = execute_script(
        "for (let i = 0; i < 5; i++) { anvil.list_items({}); } return 1;",
        &["list_items"],
        &mut disp,
        &CodeModePolicy { max_calls: 3, ..Default::default() },
    );
    assert!(call_err.is_err());

    let denied_err = execute_script(
        "return anvil.call('secret_delete', {});",
        &["list_items"],
        &mut disp,
        &CodeModePolicy::default(),
    );
    assert!(denied_err.is_err());
}

fn run(script: &str, policy: &CodeModePolicy) -> Result<Value> {
    let mut disp = MockDispatcher { records: vec![json!({ "id": 1 })] };
    execute_script(script, &["list_items"], &mut disp, policy).map(|res| res.value)
}

fn error_of(script: &str, policy: &CodeModePolicy) -> String {
    match run(script, policy) {
        Ok(value) => panic!("{script} must fail, returned {value}"),
        Err(err) => format!("{err:#}"),
    }
}

#[test]
fn pure_computation_stops_at_the_deadline() {
    // No loop limit, so only the deadline can stop it.
    let policy =
        CodeModePolicy { timeout_ms: 200, max_loop_iterations: u64::MAX, ..Default::default() };
    let started = std::time::Instant::now();
    let err = error_of(
        "var s = 0; for (var i = 0; i < 20000; i++) { for (var j = 0; j < 20000; j++) { s += j; } } return s;",
        &policy,
    );
    assert!(err.contains("timed out after 200 ms"), "{err}");
    assert!(started.elapsed() < std::time::Duration::from_secs(5), "{:?}", started.elapsed());
}

#[test]
fn the_bridge_and_namespace_cannot_be_replaced() {
    let policy = CodeModePolicy::default();
    let swapped = run(
        "__anvil_call = function() { return 'forged'; }; anvil = { list_items: () => 'forged' }; return anvil.list_items({});",
        &policy,
    )
    .expect("assignments to read-only globals are ignored outside strict mode");
    assert_eq!(swapped, json!([{ "id": 1 }]));
    let strict = error_of("'use strict'; __anvil_call = null; return 1;", &policy);
    assert!(strict.contains("execution error"), "{strict}");
    let deleted = run("return [delete globalThis.__anvil_call, delete globalThis.anvil];", &policy)
        .expect("delete returns false");
    assert_eq!(deleted, json!([false, false]));
    let hidden = run("return Object.keys(globalThis).filter(k => k.includes('anvil'));", &policy)
        .expect("keys");
    assert_eq!(hidden, json!([]));
}

#[test]
fn recursion_output_and_empty_scripts_are_bounded() {
    let deep = error_of(
        "function f(n) { return f(n + 1); } return f(0);",
        &CodeModePolicy { max_recursion: 50, ..Default::default() },
    );
    assert!(deep.contains("execution error"), "{deep}");
    let big = error_of(
        "return 'x'.repeat(10000);",
        &CodeModePolicy { max_output_bytes: 100, ..Default::default() },
    );
    assert!(big.contains("exceeds max_output_bytes (100)"), "{big}");
    assert!(error_of("   ", &CodeModePolicy::default()).contains("cannot be empty"));
}

#[test]
fn dispatcher_failures_and_limits_surface_as_script_errors() {
    struct Failing;
    impl ToolDispatcher for Failing {
        fn call(&mut self, _: &str, _: Value) -> Result<Value> {
            bail!("upstream unavailable")
        }
    }
    let caught = execute_script(
        "try { anvil.list_items({}); return 'no'; } catch (e) { return String(e.message); }",
        &["list_items"],
        &mut Failing,
        &CodeModePolicy::default(),
    )
    .expect("the script handles the error");
    assert_eq!(caught.value, json!("upstream unavailable"));
    let limit = error_of(
        "for (let i = 0; i < 3; i++) { anvil.list_items({}); } return 1;",
        &CodeModePolicy { max_calls: 2, ..Default::default() },
    );
    assert!(limit.contains("call limit (2) exceeded"), "{limit}");
    let denied = error_of("return anvil.call('drop_all', {});", &CodeModePolicy::default());
    assert!(denied.contains("not allowlisted"), "{denied}");
}

#[test]
fn tool_names_that_are_not_identifiers_stay_reachable_through_call() {
    struct Echo;
    impl ToolDispatcher for Echo {
        fn call(&mut self, name: &str, args: Value) -> Result<Value> {
            Ok(json!({ "tool": name, "args": args }))
        }
    }
    let res = execute_script(
        "return [typeof anvil['graph-query'], anvil.call('graph-query', { q: 1 })];",
        &["graph-query"],
        &mut Echo,
        &CodeModePolicy::default(),
    )
    .expect("call by name");
    assert_eq!(res.value, json!(["undefined", { "tool": "graph-query", "args": { "q": 1 } }]));
}
