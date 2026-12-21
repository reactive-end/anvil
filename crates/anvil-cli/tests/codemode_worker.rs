//! Code Mode scripts run in a worker process of the `anvil` binary: tool calls go through the
//! host, errors and timeouts come back, and a script past its memory cap dies alone.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use anvil_codemode::{CodeModePolicy, ToolDispatcher, execute_script, use_worker_process};
use anyhow::Result;
use serde_json::{Value, json};

struct Echo {
    calls: usize,
}

impl ToolDispatcher for Echo {
    fn call(&mut self, name: &str, args: Value) -> Result<Value> {
        self.calls += 1;
        Ok(json!({ "tool": name, "args": args }))
    }
}

fn run(script: &str, policy: &CodeModePolicy) -> (Result<Value>, usize) {
    use_worker_process(PathBuf::from(env!("CARGO_BIN_EXE_anvil")));
    let mut host = Echo { calls: 0 };
    let outcome = execute_script(script, &["echo"], &mut host, policy).map(|res| res.value);
    (outcome, host.calls)
}

#[test]
fn tool_calls_go_through_the_host_and_the_value_comes_back() {
    let script = "const a = anvil.echo({ n: 1 }); const b = anvil.echo({ n: 2 }); return [a.args.n, b.args.n];";
    let (value, calls) = run(script, &CodeModePolicy::default());
    assert_eq!(value.expect("script runs"), json!([1, 2]));
    assert_eq!(calls, 2);
}

#[test]
fn script_errors_and_allowlist_refusals_come_back_from_the_worker() {
    let (thrown, _) = run("throw new Error('boom');", &CodeModePolicy::default());
    assert!(format!("{:#}", thrown.expect_err("throws")).contains("boom"));
    let (refused, calls) = run("return anvil.call('rm', {});", &CodeModePolicy::default());
    assert!(format!("{:#}", refused.expect_err("refused")).contains("not allowlisted"));
    assert_eq!(calls, 0);
}

#[test]
fn a_long_native_call_is_stopped_at_the_deadline() {
    let policy = CodeModePolicy { timeout_ms: 300, ..CodeModePolicy::default() };
    let started = Instant::now();
    let (outcome, _) =
        run("return Array.from({ length: 3000000 }, (_, i) => i * 2).length;", &policy);
    let err = format!("{:#}", outcome.expect_err("must not finish in 300 ms"));
    assert!(err.contains("timed out"), "{err}");
    assert!(started.elapsed() < Duration::from_secs(5), "stopped late: {:?}", started.elapsed());
}

#[test]
fn a_script_past_its_memory_cap_dies_alone() {
    let policy = CodeModePolicy { max_memory_mb: 768, ..CodeModePolicy::default() };
    let (outcome, _) = run("return 'x'.repeat(2 ** 31).length;", &policy);
    let err = format!("{:#}", outcome.expect_err("2 GiB string under a 768 MiB cap"));
    assert!(err.contains("ran out of memory"), "{err}");
    let (next, _) = run("return 1 + 1;", &CodeModePolicy::default());
    assert_eq!(next.expect("the host keeps serving"), json!(2));

    let policy = CodeModePolicy { max_memory_mb: 256, timeout_ms: 20_000, ..policy };
    let growing = "let text = 'x'.repeat(100000); while (true) { text += text; }";
    let (outcome, _) = run(growing, &policy);
    let err = format!("{:#}", outcome.expect_err("a script that keeps growing"));
    assert!(err.contains("ran out of memory"), "{err}");
}
