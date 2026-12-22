//! Anvil's skills over MCP (extension `io.modelcontextprotocol/skills`, SEP-2640): `skills/list`,
//! `skills/get`, and the same files through `resources/list` and `resources/read`. An agent that
//! connects to the server without `anvil sync` in the repository gets the workflows this way.

use std::path::Path;

use anvil_adapters::templates::{EMBEDDED_SKILLS, EmbeddedSkill};
use anvil_core::self_update::sha256_hex;
use serde_json::{Map, Value, json};

use crate::protocol::{self, Era};
use crate::transport::{INVALID_PARAMS, JsonRpcResponse};

pub const EXTENSION: &str = "io.modelcontextprotocol/skills";
const URI_ROOT: &str = "skill://anvil/";
const SKILL_FILE: &str = "SKILL.md";
const MIME: &str = "text/markdown";
/// Where `anvil sync` writes the skills for the agents that read them from disk.
const SYNCED_DIRS: &[&str] = &[".claude/skills", ".agents/skills", ".cursor/skills"];

/// Answers the methods of the extension and of resources; `None` for any other method.
pub fn dispatch(
    root: &Path,
    id: &Value,
    method: &str,
    params: Option<&Value>,
    era: Era,
) -> Option<JsonRpcResponse> {
    let listed = || EMBEDDED_SKILLS.iter().filter(|skill| !is_synced(root, skill));
    let result = match method {
        "skills/list" => json!({ "skills": listed().map(describe).collect::<Vec<_>>() }),
        "resources/list" => json!({ "resources": listed().map(resource).collect::<Vec<_>>() }),
        "resources/templates/list" => json!({ "resourceTemplates": [] }),
        "skills/get" | "resources/read" => {
            let uri = params.and_then(|p| p.get("uri")).and_then(Value::as_str);
            let Some(skill) = uri.and_then(find) else {
                let message = format!("{method}: unknown uri {}", uri.unwrap_or("(none given)"));
                return Some(JsonRpcResponse::err(id.clone(), INVALID_PARAMS, message));
            };
            if method == "skills/get" {
                json!({ "skill": describe(skill) })
            } else {
                let content =
                    json!({ "uri": uri_of(skill), "mimeType": MIME, "text": text(skill) });
                json!({ "contents": [content] })
            }
        }
        _ => return None,
    };
    Some(JsonRpcResponse::ok(id.clone(), protocol::cacheable_result(era, result)))
}

/// Listing a skill the agent already reads from the repository would only show it twice; it can
/// still be read by its URI.
fn is_synced(root: &Path, skill: &EmbeddedSkill) -> bool {
    SYNCED_DIRS.iter().any(|dir| root.join(dir).join(skill.name).join(SKILL_FILE).is_file())
}

fn uri_of(skill: &EmbeddedSkill) -> String {
    format!("{URI_ROOT}{}/{SKILL_FILE}", skill.name)
}

fn find(uri: &str) -> Option<&'static EmbeddedSkill> {
    EMBEDDED_SKILLS.iter().find(|skill| uri_of(skill) == uri)
}

/// The file as every platform serves it: a Windows build may embed CRLF, which would change its
/// digest.
fn text(skill: &EmbeddedSkill) -> String {
    skill.skill_md.replace("\r\n", "\n")
}

fn describe(skill: &EmbeddedSkill) -> Value {
    let text = text(skill);
    let file = json!({
        "uri": uri_of(skill),
        "digest": format!("sha256:{}", sha256_hex(text.as_bytes())),
        "size": text.len(),
    });
    json!({ "uri": uri_of(skill), "frontmatter": frontmatter(&text), "resources": [file] })
}

fn resource(skill: &EmbeddedSkill) -> Value {
    let front = frontmatter(&text(skill));
    json!({
        "uri": uri_of(skill),
        "name": front.get("name"),
        "description": front.get("description"),
        "mimeType": MIME,
    })
}

/// The `key: value` lines between the opening `---` and the next one.
fn frontmatter(text: &str) -> Map<String, Value> {
    text.lines()
        .skip(1)
        .take_while(|line| line.trim_end() != "---")
        .filter_map(|line| line.split_once(": "))
        .map(|(key, value)| (key.trim().to_owned(), json!(value.trim())))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODERN: Era = Era::Modern { tasks: false };

    fn ask(root: &Path, method: &str, params: Value) -> JsonRpcResponse {
        dispatch(root, &json!(1), method, Some(&params), MODERN).expect("known method")
    }

    #[test]
    fn a_listed_skill_can_be_read_and_its_digest_matches() {
        let dir = tempfile::tempdir().expect("tmp");
        let listed = ask(dir.path(), "skills/list", json!({})).result.expect("result");
        assert_eq!(listed["resultType"], "complete");
        assert!(listed["ttlMs"].is_u64() && listed["cacheScope"] == "public", "{listed}");
        let skills = listed["skills"].as_array().expect("skills");
        assert_eq!(skills.len(), EMBEDDED_SKILLS.len());
        for skill in skills {
            let uri = skill["uri"].as_str().expect("uri");
            let name = skill["frontmatter"]["name"].as_str().expect("name");
            assert!(uri.ends_with(&format!("/{name}/SKILL.md")), "{uri}");
            assert!(skill["frontmatter"]["description"].as_str().is_some_and(|d| d.len() > 20));
            let read = ask(dir.path(), "resources/read", json!({ "uri": uri })).result;
            let read = read.expect("read");
            let text = read["contents"][0]["text"].as_str().expect("text");
            let file = &skill["resources"][0];
            assert_eq!(file["size"], text.len());
            assert_eq!(file["digest"], format!("sha256:{}", sha256_hex(text.as_bytes())));
            let got = ask(dir.path(), "skills/get", json!({ "uri": uri })).result.expect("get");
            assert_eq!(&got["skill"], skill);
        }
    }

    #[test]
    fn a_skill_synced_to_the_repository_is_not_listed_twice_but_still_served() {
        let dir = tempfile::tempdir().expect("tmp");
        let synced = dir.path().join(".claude/skills/visual-qa");
        std::fs::create_dir_all(&synced).expect("dir");
        std::fs::write(synced.join(SKILL_FILE), "ours").expect("write");
        for (method, field) in [("skills/list", "skills"), ("resources/list", "resources")] {
            let result = ask(dir.path(), method, json!({})).result.expect("result");
            let entries = result[field].as_array().expect("entries");
            assert_eq!(entries.len(), EMBEDDED_SKILLS.len() - 1);
            assert!(!result.to_string().contains("skill://anvil/visual-qa/"), "{result}");
        }
        let uri = json!({ "uri": "skill://anvil/visual-qa/SKILL.md" });
        assert!(ask(dir.path(), "skills/get", uri).result.is_some());
    }

    #[test]
    fn an_unknown_uri_is_an_invalid_parameter() {
        let dir = tempfile::tempdir().expect("tmp");
        for params in [json!({}), json!({ "uri": "skill://anvil/../../etc/passwd" })] {
            for method in ["skills/get", "resources/read"] {
                let error = ask(dir.path(), method, params.clone()).error.expect("error");
                assert_eq!(error.code, INVALID_PARAMS, "{method}");
            }
        }
    }
}
