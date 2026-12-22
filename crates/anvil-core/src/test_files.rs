//! Which files hold tests, by the naming conventions of each language.

/// Attribute paths, besides any ending in `test`, that turn a Rust function into a test.
const RUST_TEST_ATTRIBUTES: &[&str] = &["rstest", "test_case", "quickcheck", "wasm_bindgen_test"];

/// `true` for a file a test runner can be pointed at: its own name says it is a test, or it sits
/// in the `tests/` folder of a language that runs every file there (Rust, Godot).
pub fn is_runnable_test_file(rel_path: &str) -> bool {
    let norm = normalize(rel_path);
    let name = file_name(&norm);
    let in_tests_dir = norm.starts_with("tests/") || norm.contains("/tests/");
    let in_test_dir = norm.starts_with("test/") || norm.contains("/test/");
    let by_language = match name.rsplit_once('.').map_or("", |(_, ext)| ext) {
        "rs" => in_tests_dir || name == "tests.rs" || has_suffix(name, &["_test.rs", "_tests.rs"]),
        "gd" => in_tests_dir || in_test_dir || name.ends_with("_test.gd"),
        "py" => name.ends_with("_test.py"),
        "dart" => name.ends_with("_test.dart"),
        "kt" => name.ends_with("test.kt"),
        "php" => name.ends_with("test.php"),
        _ => false,
    };
    by_language
        || norm.contains("/__tests__/")
        || name.contains(".test.")
        || name.contains(".spec.")
        || (name.starts_with("test_") && !name.ends_with(".rs"))
}

/// `true` for any file of a test suite, its helpers and fixtures included.
pub fn is_test_file(rel_path: &str) -> bool {
    let norm = normalize(rel_path);
    is_runnable_test_file(&norm)
        || norm.starts_with("tests/")
        || norm.starts_with("test/")
        || norm.starts_with("__tests__/")
        || norm.contains("/tests/")
        || norm.contains("/test/")
}

/// `true` when Rust `source` holds test functions, as a `#[cfg(test)]` module does.
pub fn has_rust_tests(source: &str) -> bool {
    source.lines().any(is_rust_test_attribute)
}

/// `true` for an attribute line that makes the next function a test: `#[test]`, `#[tokio::test]`,
/// `#[rstest]`.
pub fn is_rust_test_attribute(line: &str) -> bool {
    let Some(inner) = line.trim_start().strip_prefix("#[") else {
        return false;
    };
    let path = inner.split(['(', ']', ' ', '=']).next().unwrap_or(inner);
    let last = path.rsplit("::").next().unwrap_or(path);
    last == "test" || RUST_TEST_ATTRIBUTES.contains(&last)
}

fn normalize(rel_path: &str) -> String {
    rel_path.replace('\\', "/").to_ascii_lowercase()
}

fn file_name(norm: &str) -> &str {
    norm.rsplit('/').next().unwrap_or(norm)
}

fn has_suffix(name: &str, suffixes: &[&str]) -> bool {
    suffixes.iter().any(|suffix| name.ends_with(suffix))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runnable_tests_are_told_from_sources_and_from_suite_helpers() {
        for test in [
            "src/calc/tests.rs",
            "crates/x/tests/api.rs",
            "src/guard/bypass_tests.rs",
            "src/a.test.ts",
            "src/__tests__/a.ts",
            "pkg/test_models.py",
            "app/OrderTest.php",
            "test/player.gd",
            r"src\calc\tests.rs",
        ] {
            assert!(is_runnable_test_file(test) && is_test_file(test), "{test}");
        }
        for helper in ["src/test/kotlin/Fixtures.kt", "tests/helpers.ts", "test/setup.js"] {
            assert!(!is_runnable_test_file(helper) && is_test_file(helper), "{helper}");
        }
        for source in ["src/test_tampering.rs", "src/contests.rs", "src/login.ts", "src/latest.py"]
        {
            assert!(!is_test_file(source), "{source}");
        }
    }

    #[test]
    fn rust_test_attributes_are_recognized_wherever_they_come_from() {
        for attr in ["#[test]", "    #[tokio::test(flavor = \"current_thread\")]", "#[rstest]"] {
            assert!(is_rust_test_attribute(attr), "{attr}");
        }
        for other in ["#[cfg(test)]", "// #[test]", "#[derive(Debug)]", "let test = 1;"] {
            assert!(!is_rust_test_attribute(other), "{other}");
        }
        assert!(has_rust_tests(
            "fn a() {}\n#[cfg(test)]\nmod t {\n    #[test]\n    fn b() {}\n}\n"
        ));
        assert!(!has_rust_tests("fn a() {}\n"));
    }
}
