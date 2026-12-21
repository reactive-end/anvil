use anvil_core::test_files::is_test_file;
use anvil_core::test_tampering::{
    check_inline_test_tampering, check_test_files_tampering, check_test_tampering_diff,
};
use rustc_hash::FxHashMap;

#[test]
fn recognizes_test_paths_and_detects_skip_and_dropped_assertions() {
    assert!(is_test_file("crates/anvil-core/tests/foo_tests.rs"));
    assert!(is_test_file("src/auth/login.spec.ts"));
    assert!(!is_test_file("src/auth/login.ts"));

    let skip_marker = concat!("it", ".skip(");
    let diff = format!(
        "@@ -1,4 +1,2 @@\n-assert_eq!(a, 1);\n-assert_eq!(b, 2);\n+{skip_marker}'disabled', () => {{}});\n"
    );
    let diags = check_test_tampering_diff("src/auth.spec.ts", &diff);
    assert_eq!(diags.len(), 2);
    assert!(diags.iter().all(|d| d.rule == "no-test-tampering"));

    let bare_allow = "+// anvil-allow(no-test-tampering)\n-assert_eq!(a, 1);\n-assert_eq!(b, 2);\n";
    assert!(
        !check_test_tampering_diff("src/auth.spec.ts", bare_allow).is_empty(),
        "bare anvil-allow without `: <reason>` must NOT bypass test tampering guard"
    );

    let allowed = "+// anvil-allow(no-test-tampering): replaced by e2e suite\n-assert_eq!(a, 1);\n-assert_eq!(b, 2);\n";
    assert!(check_test_tampering_diff("src/auth.spec.ts", allowed).is_empty());
}

#[test]
fn catches_rust_ignore_avoids_iter_skip_fp_and_supports_py_dart_gd_php() {
    assert!(is_test_file("test/widget_test.dart"));
    assert!(is_test_file("tests/player_test.gd"));

    let rust_ignore = "@@ -1,2 +1,3 @@\n #[test]\n+#[ignore = \"slow\"]\n fn slow_case() {}\n";
    let ignore_diags = check_test_tampering_diff("crates/demo/tests/unit_test.rs", rust_ignore);
    assert_eq!(ignore_diags.len(), 1);
    assert!(ignore_diags[0].message.contains("#[ignore"));

    let quoted_fixture = concat!(
        "@@ -40,1 +40,3 @@\n let a = 1;\n",
        "+    let fixture = \"+#[ignore = \\\"slow\\\"]\";\n",
        "+    let js = 'it.skip(';\n",
    );
    assert!(
        check_test_tampering_diff("crates/demo/tests/unit_test.rs", quoted_fixture).is_empty(),
        "markers quoted inside string literals are fixtures, not skipped tests"
    );
    let after_literal =
        "@@ -40,1 +40,3 @@\n let a = 1;\n+const s = 'x';\n+it.skip('later', () => {});\n";
    let located = check_test_tampering_diff("src/a.spec.ts", after_literal);
    assert_eq!(located.len(), 1);
    assert_eq!(located[0].line, 42, "diagnostics must point at the offending line");

    let iter_skip = "@@ -1,2 +1,2 @@\n-let items: Vec<_> = src.iter().collect();\n+let items: Vec<_> = src.iter().skip(1).collect();\n";
    assert!(
        check_test_tampering_diff("crates/demo/tests/unit_test.rs", iter_skip).is_empty(),
        "iter().skip(1) must not false-positive"
    );

    let py_removed = "@@ -1,3 +1,1 @@\n-    assert a == 1\n-    assert b == 2\n";
    assert_eq!(check_test_tampering_diff("tests/test_math.py", py_removed).len(), 1);

    let php_removed = "@@ -1,3 +1,1 @@\n-$this->assertSame(1, $a);\n-$this->assertCount(2, $b);\n";
    assert_eq!(check_test_tampering_diff("tests/OrderTest.php", php_removed).len(), 1);
}

fn change(files: &[(&str, &str)]) -> (FxHashMap<String, String>, Vec<String>) {
    let diffs = files.iter().map(|(rel, diff)| ((*rel).to_owned(), (*diff).to_owned())).collect();
    (diffs, files.iter().map(|(rel, _)| (*rel).to_owned()).collect())
}

fn inline_messages(files: &[(&str, &str)]) -> Vec<String> {
    let (diffs, changed) = change(files);
    check_inline_test_tampering(&diffs, &changed).into_iter().map(|d| d.message).collect()
}

#[test]
fn one_dropped_assertion_is_enough_and_a_changed_one_is_not() {
    let dropped = "@@ -1,2 +1,1 @@\n expect(a).toBe(1);\n-expect(b).toBe(2);\n";
    assert_eq!(check_test_tampering_diff("src/a.test.ts", dropped).len(), 1);
    let changed = "@@ -1,1 +1,1 @@\n-expect(b).toBe(2);\n+expect(b).toBe(3);\n";
    assert!(check_test_tampering_diff("src/a.test.ts", changed).is_empty());
    let exits = "@@ -1,1 +1,2 @@\n a();\n+process.exit(1);\n";
    assert!(check_test_tampering_diff("src/a.test.ts", exits).is_empty(), "`exit(` is not `xit(`");
}

#[test]
fn unit_tests_inside_rust_sources_cannot_be_dropped_or_ignored() {
    let ignored = "@@ -8,2 +8,3 @@ mod tests {\n     #[test]\n+    #[ignore]\n     fn adds() {}\n";
    assert!(inline_messages(&[("src/calc.rs", ignored)])[0].contains("#[ignore"));

    let removed = "@@ -5,6 +5,0 @@\n-#[cfg(test)]\n-mod tests {\n-    #[test]\n-    fn adds() {\n-        assert_eq!(super::add(1, 2), 3);\n-    }\n-}\n";
    assert_eq!(
        inline_messages(&[("src/calc.rs", removed)]),
        ["change removed 1 unit test(s) while adding only 0"]
    );

    let weaker = "@@ -8,3 +8,2 @@ mod tests {\n         let sum = add(1, 2);\n-        assert_eq!(sum, 3);\n";
    assert!(inline_messages(&[("src/calc.rs", weaker)])[0].contains("lost 1 assertion"));
}

#[test]
fn moved_tests_production_asserts_and_deleted_sources_pass() {
    let removed = "@@ -6,3 +6,0 @@ mod tests {\n-    #[test]\n-    fn adds() {\n-        assert_eq!(add(1, 2), 3);\n";
    let moved = "@@ -0,0 +1,3 @@\n+#[test]\n+fn adds() {\n+    assert_eq!(add(1, 2), 3);\n";
    assert!(inline_messages(&[("src/calc.rs", removed), ("src/calc/tests.rs", moved)]).is_empty());

    let production = "@@ -3,2 +3,1 @@ fn add(a: i32) {\n-    assert!(a > 0);\n     a\n";
    assert!(inline_messages(&[("src/calc.rs", production)]).is_empty());

    let deleted =
        format!("diff --git a/src/calc.rs b/src/calc.rs\ndeleted file mode 100644\n{removed}");
    assert!(inline_messages(&[("src/calc.rs", &deleted)]).is_empty());

    let allowed =
        format!("{removed}+    // anvil-allow(no-test-tampering): covered by the api suite\n");
    assert!(inline_messages(&[("src/calc.rs", &allowed)]).is_empty());
}

#[test]
fn a_test_file_that_moved_did_not_lose_its_assertions() {
    let body = ["assert_eq!(total(2), 4);", "assert_eq!(total(3), 6);", "assert!(is_ready());"];
    let diff = |sign: char, lines: &[&str]| {
        let text: Vec<String> = lines.iter().map(|l| format!("{sign}    {l}")).collect();
        format!("@@ -1,3 +1,3 @@\n{}\n", text.join("\n"))
    };
    let (old, new) = ("src/roles/tests.rs".to_owned(), "src/shell/tests.rs".to_owned());
    let changed = [old.clone(), new.clone()];
    let mut diffs = FxHashMap::default();
    diffs.insert(old.clone(), diff('-', &body));
    diffs.insert(new.clone(), diff('+', &body));
    assert!(check_test_files_tampering(&diffs, &changed).is_empty());

    // One line written once elsewhere stands for one of the lines removed, not for all of them.
    diffs.insert(new, diff('+', &body[..1]));
    let found = check_test_files_tampering(&diffs, &changed);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].file, old);
    assert!(found[0].message.contains("removed 2 assertion(s)"), "{}", found[0].message);
}

#[test]
fn a_renamed_test_file_may_change_an_assertion_but_not_lose_it() {
    let (old, new) = ("src/roles/tests.rs".to_owned(), "src/shell/tests.rs".to_owned());
    let changed = [old.clone()];
    let gone = "diff --git a/x b/x\ndeleted file mode 100644\n@@ -1,3 +0,0 @@\n-assert!(a());\n-assert!(b());\n-assert_eq!(c(), 1);\n";
    let mut diffs = FxHashMap::default();
    diffs.insert(old, gone.to_owned());
    let kept = "@@ -0,0 +1,3 @@\n+assert!(a());\n+assert!(b());\n+assert_eq!(c(), 2);\n";
    diffs.insert(new.clone(), kept.to_owned());
    assert!(check_test_files_tampering(&diffs, &changed).is_empty());

    diffs.insert(new, "@@ -0,0 +1,2 @@\n+assert!(a());\n+assert!(b());\n".to_owned());
    assert_eq!(check_test_files_tampering(&diffs, &changed).len(), 1);
}
