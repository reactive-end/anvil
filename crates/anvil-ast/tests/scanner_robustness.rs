//! The hand-written scanners (GDScript, Godot scenes and shaders, Vue/Svelte SFC) must never
//! panic: with `panic = "abort"` one bad file would end `check`, the daemon and the MCP server.
//! Deterministic combinations of awkward fragments stand in for a fuzzer.

use std::path::Path;

use anvil_ast::analyze_file;
use anvil_core::config::AnvilConfig;

const FRAGMENTS: &[&str] = &[
    "\"",
    "'",
    "\"\"\"",
    "\\",
    "\\é",
    "\"\\é\"",
    "'\\ñ'",
    "é",
    "日本",
    "🦀",
    "(",
    ")",
    "]",
    "[",
    "{",
    "}",
    "func f(a]):",
    "func g(",
    "\n",
    "\t",
    "#",
    "## doc",
    "var x = \"",
    "extends Node",
    "<script>",
    "</script>",
    "<template>",
    "<!--",
    "-->",
    "[gd_scene",
    "[ext_resource path=\"res://",
    "ExtResource(\"",
    "uniform",
    "shader_type spatial;",
    "/*",
    "*/",
];

const PATHS: &[&str] =
    &["a.gd", "scene.tscn", "data.tres", "fx.gdshader", "App.vue", "App.svelte", "p.php"];

fn analyze_all(source: &str) {
    for path in PATHS {
        // Errors are fine; a panic would abort the test binary and fail the suite.
        let _ = analyze_file(Path::new(path), source, &AnvilConfig::default());
    }
}

#[test]
fn reported_crash_inputs_are_handled() {
    analyze_all("extends Node\nfunc boom():\n\tvar s = \"\\é\"\n\treturn s\n");
    analyze_all("extends Node\nfunc f(a]):\n\tpass\n");
    analyze_all("var s = '\\");
}

#[test]
fn awkward_fragment_pairs_and_triples_never_panic() {
    for a in FRAGMENTS {
        for b in FRAGMENTS {
            analyze_all(&format!("{a}{b}"));
            analyze_all(&format!("extends Node\nfunc f():\n\t{a} {b}\n"));
        }
    }
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    for _ in 0..400 {
        let mut source = String::new();
        for _ in 0..6 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let idx = usize::try_from(seed % FRAGMENTS.len() as u64).unwrap_or(0);
            source.push_str(FRAGMENTS[idx]);
        }
        analyze_all(&source);
    }
}
