//! Imports the resolvers used to miss: Rust `use super::*` / `use crate::*`, Python
//! `from . import x`, Kotlin `import pkg.*`, and per-app `tsconfig.json` files in a monorepo.

use std::fs;
use std::path::Path;

use anvil_core::config::AnvilConfig;
use anvil_graph::CodeGraphEngine;
use tempfile::TempDir;

fn write_files(root: &Path, files: &[(&str, &str)]) {
    for (rel, content) in files {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        fs::write(path, content).expect("write fixture");
    }
}

fn impacted_by(engine: &CodeGraphEngine, changed: &str) -> Vec<String> {
    engine
        .blast_radius(&[changed.to_owned()], 2)
        .impacted_files
        .into_iter()
        .map(|impact| impact.file)
        .collect()
}

fn build(files: &[(&str, &str)]) -> (TempDir, CodeGraphEngine) {
    let dir = TempDir::new().expect("tempdir");
    write_files(dir.path(), files);
    let engine = CodeGraphEngine::build(dir.path(), AnvilConfig::default()).expect("build");
    (dir, engine)
}

#[test]
fn rust_glob_import_of_the_parent_module_depends_on_it() {
    let (_dir, engine) = build(&[
        ("Cargo.toml", "[package]\nname = \"shapes\"\nversion = \"0.1.0\"\n"),
        ("src/lib.rs", "pub mod shapes;\n"),
        ("src/shapes.rs", "pub mod circle;\n\npub fn unit() -> f64 {\n    1.0\n}\n"),
        ("src/shapes/circle.rs", "use super::*;\n\npub fn area() -> f64 {\n    unit() * 3.0\n}\n"),
    ]);
    assert!(impacted_by(&engine, "src/shapes.rs").contains(&"src/shapes/circle.rs".to_owned()));
}

#[test]
fn rust_glob_import_of_the_crate_root_depends_on_it() {
    let (_dir, engine) = build(&[
        ("Cargo.toml", "[package]\nname = \"tools\"\nversion = \"0.1.0\"\n"),
        ("src/lib.rs", "pub mod util;\n\npub const LIMIT: usize = 3;\n"),
        (
            "src/util.rs",
            "use crate::*;\n\npub fn capped(n: usize) -> usize {\n    n.min(LIMIT)\n}\n",
        ),
    ]);
    assert!(impacted_by(&engine, "src/lib.rs").contains(&"src/util.rs".to_owned()));
}

#[test]
fn rust_super_glob_inside_an_inline_test_module_stays_in_its_file() {
    let calc = "pub fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    #[test]\n    fn adds() {\n        assert_eq!(add(1, 2), 3);\n    }\n}\n";
    let (_dir, engine) = build(&[
        ("Cargo.toml", "[package]\nname = \"calc\"\nversion = \"0.1.0\"\n"),
        ("src/lib.rs", "pub mod calc;\n\npub fn root() {}\n"),
        ("src/calc.rs", calc),
    ]);
    assert!(
        !impacted_by(&engine, "src/lib.rs").contains(&"src/calc.rs".to_owned()),
        "`use super::*` in `mod tests` refers to calc.rs itself, not to lib.rs"
    );
}

#[test]
fn python_from_dot_import_of_a_submodule_depends_on_that_submodule() {
    let (_dir, engine) = build(&[
        ("pkg/__init__.py", "VERSION = \"1.0\"\n"),
        ("pkg/helpers.py", "def slug(text):\n    return text.lower()\n"),
        (
            "pkg/views.py",
            "from . import helpers\n\n\ndef render(title):\n    return helpers.slug(title)\n",
        ),
        ("pkg/about.py", "from . import VERSION\n\n\ndef about():\n    return VERSION\n"),
    ]);
    assert!(impacted_by(&engine, "pkg/helpers.py").contains(&"pkg/views.py".to_owned()));
    assert!(
        impacted_by(&engine, "pkg/__init__.py").contains(&"pkg/about.py".to_owned()),
        "a name that is no submodule still comes from the package's __init__.py"
    );
}

#[test]
fn kotlin_wildcard_import_depends_on_every_file_of_the_package() {
    let (_dir, engine) = build(&[
        (
            "src/main/kotlin/com/app/util/Strings.kt",
            "package com.app.util\n\nfun slug(s: String): String = s.lowercase()\n",
        ),
        (
            "src/main/kotlin/com/app/util/Numbers.kt",
            "package com.app.util\n\nfun twice(n: Int): Int = n * 2\n",
        ),
        (
            "src/main/kotlin/com/app/Main.kt",
            "package com.app\n\nimport com.app.util.*\n\nfun main() {\n    println(slug(\"A\") + twice(2))\n}\n",
        ),
    ]);
    let main = "src/main/kotlin/com/app/Main.kt".to_owned();
    for file in
        ["src/main/kotlin/com/app/util/Strings.kt", "src/main/kotlin/com/app/util/Numbers.kt"]
    {
        assert!(impacted_by(&engine, file).contains(&main), "{file} must reach Main.kt");
    }
}

#[test]
fn each_app_resolves_aliases_with_its_own_tsconfig() {
    let (_dir, engine) = build(&[
        (
            "tsconfig.json",
            r#"{ "compilerOptions": { "baseUrl": ".", "paths": { "@/*": ["shared/*"] } } }"#,
        ),
        ("apps/web/tsconfig.json", r#"{ "compilerOptions": { "paths": { "@/*": ["./src/*"] } } }"#),
        ("apps/web/src/lib/format.ts", "export const fmt = (n: number) => n.toFixed(2);\n"),
        (
            "apps/web/src/page.ts",
            "import { fmt } from '@/lib/format';\nexport const page = fmt(1);\n",
        ),
        ("shared/lib/format.ts", "export const fmt = (n: number) => String(n);\n"),
        (
            "packages/cli/use.ts",
            "import { fmt } from '@/lib/format';\nexport const used = fmt(2);\n",
        ),
    ]);
    let web = impacted_by(&engine, "apps/web/src/lib/format.ts");
    assert!(web.contains(&"apps/web/src/page.ts".to_owned()), "web alias: {web:?}");
    assert!(!web.contains(&"packages/cli/use.ts".to_owned()), "web alias leaked: {web:?}");
    let shared = impacted_by(&engine, "shared/lib/format.ts");
    assert!(shared.contains(&"packages/cli/use.ts".to_owned()), "root alias: {shared:?}");
    assert!(!shared.contains(&"apps/web/src/page.ts".to_owned()), "root alias leaked: {shared:?}");
}
