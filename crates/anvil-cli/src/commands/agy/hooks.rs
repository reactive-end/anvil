//! Whether Anvil's hooks will run inside an `agy` session: the repository must register them in
//! `.agents/hooks.json` and the user must have trusted the workspace in agy.

use std::fs;
use std::path::Path;

use anvil_core::user_config::home_dir;
use serde_json::Value;

const PRE_TOOL_USE_COMMAND: &str = "anvil hook PreToolUse --adapter antigravity";

/// `"active"`, or `"inactive: <why>"`; a warning, never a failure.
pub fn status(root: &Path) -> String {
    let settings = home_dir()
        .map(|home| home.join(".gemini").join("antigravity-cli").join("settings.json"))
        .and_then(|path| fs::read_to_string(path).ok());
    status_from(root, fs::read_to_string(root.join(".agents/hooks.json")).ok(), settings)
}

fn status_from(root: &Path, hooks_json: Option<String>, settings: Option<String>) -> String {
    if !hooks_json.is_some_and(|text| registers_pre_tool_use(&text)) {
        return "inactive: .agents/hooks.json has no Anvil PreToolUse hook; run `anvil sync`"
            .to_owned();
    }
    if !is_trusted(&root.to_string_lossy(), settings.as_deref()) {
        return "inactive: workspace not trusted in agy; run agy once in this folder and trust it"
            .to_owned();
    }
    "active".to_owned()
}

fn registers_pre_tool_use(text: &str) -> bool {
    serde_json::from_str::<Value>(text)
        .is_ok_and(|json| any_string(&json, &|s| s.contains(PRE_TOOL_USE_COMMAND)))
}

fn any_string(value: &Value, test: &dyn Fn(&str) -> bool) -> bool {
    match value {
        Value::String(s) => test(s),
        Value::Array(items) => items.iter().any(|v| any_string(v, test)),
        Value::Object(map) => map.values().any(|v| any_string(v, test)),
        _ => false,
    }
}

/// The root equals a `trustedWorkspaces` entry of agy's settings or is inside one.
fn is_trusted(root: &str, settings: Option<&str>) -> bool {
    let Some(Value::Array(entries)) = settings
        .and_then(|text| serde_json::from_str::<Value>(text).ok())
        .and_then(|json| json.get("trustedWorkspaces").cloned())
    else {
        return false;
    };
    let root = normalize(root);
    entries.iter().filter_map(Value::as_str).map(normalize).any(|trusted| {
        !trusted.is_empty()
            && (root == trusted
                || root.strip_prefix(&trusted).is_some_and(|rest| rest.starts_with('/')))
    })
}

fn normalize(path: &str) -> String {
    let slashed = path.trim().replace('\\', "/");
    let plain = slashed.strip_prefix("//?/").unwrap_or(&slashed).trim_end_matches('/');
    if cfg!(windows) { plain.to_lowercase() } else { plain.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOOKS: &str = r#"{"hooks":{"PreToolUse":[{"hooks":[{"type":"command","command":"anvil hook PreToolUse --adapter antigravity"}]}]}}"#;

    fn settings(entries: &[&str]) -> Option<String> {
        Some(serde_json::json!({ "trustedWorkspaces": entries }).to_string())
    }

    #[test]
    fn a_trusted_parent_or_the_exact_folder_activates_the_hooks() {
        let hooks = || Some(HOOKS.to_owned());
        let parent = status_from(Path::new("/work/repo/app"), hooks(), settings(&["/work/repo"]));
        assert_eq!(parent, "active");
        let exact = status_from(Path::new("/work/repo"), hooks(), settings(&["/work/repo/"]));
        assert_eq!(exact, "active");
    }

    #[test]
    fn an_untrusted_workspace_is_reported() {
        let hooks = || Some(HOOKS.to_owned());
        for trusted in [settings(&["/work/other", "/work/repo-2"]), settings(&[]), None] {
            let report = status_from(Path::new("/work/repo"), hooks(), trusted);
            assert!(report.starts_with("inactive: workspace not trusted"), "{report}");
        }
        let broken = status_from(Path::new("/work/repo"), hooks(), Some("{nope".to_owned()));
        assert!(broken.starts_with("inactive: workspace not trusted"), "{broken}");
    }

    #[test]
    fn missing_or_foreign_hooks_files_are_reported() {
        let trusted = || settings(&["/work/repo"]);
        let none = status_from(Path::new("/work/repo"), None, trusted());
        assert!(none.starts_with("inactive: .agents/hooks.json"), "{none}");
        let other = r#"{"hooks":{"PreToolUse":[{"command":"echo hi"}]}}"#;
        let foreign = status_from(Path::new("/work/repo"), Some(other.to_owned()), trusted());
        assert!(foreign.starts_with("inactive: .agents/hooks.json"), "{foreign}");
        let unreadable =
            status_from(Path::new("/work/repo"), Some("not json".to_owned()), trusted());
        assert!(unreadable.starts_with("inactive: .agents/hooks.json"), "{unreadable}");
    }

    #[test]
    fn paths_compare_with_forward_slashes_and_the_platform_case_rule() {
        let trusted = settings(&["C:\\Users\\Dev\\Repo\\"]);
        let same = is_trusted("C:/Users/Dev/Repo/sub", trusted.as_deref());
        assert!(same);
        let cased = is_trusted("c:\\users\\dev\\repo", trusted.as_deref());
        assert_eq!(cased, cfg!(windows), "case only matters off Windows");
        assert!(!is_trusted("C:/Users/Dev/Repository", trusted.as_deref()));
    }
}
