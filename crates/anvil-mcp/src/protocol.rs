//! Protocol eras: the legacy `initialize` handshake (2024-11-05 to 2025-11-25) and the stateless
//! 2026-07-28 revision, where every request names its version and capabilities in `_meta`, the
//! server answers `server/discover`, every result says its `resultType`, and list results carry
//! cache hints. The server speaks both: how a request opens decides how it is answered.

use serde_json::{Value, json};

use crate::skills;
use crate::transport::{INVALID_PARAMS, JsonRpcResponse};

/// The stateless revision.
pub const MODERN_VERSION: &str = "2026-07-28";
/// Versions answered through `initialize`, newest first.
pub const LEGACY_VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
/// The request names a protocol version this server does not speak.
pub const UNSUPPORTED_PROTOCOL_VERSION: i64 = -32022;
/// Extension that lets a tool call answer with a task to poll.
pub const TASKS_EXTENSION: &str = "io.modelcontextprotocol/tasks";
/// Freshness of `tools/list` and `server/discover`: the tool set only changes with the binary.
pub const LIST_TTL_MS: u64 = 3_600_000;

const META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const META_CLIENT_CAPS: &str = "io.modelcontextprotocol/clientCapabilities";
const META_SERVER_INFO: &str = "io.modelcontextprotocol/serverInfo";

/// How a request is answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Era {
    /// No version in `_meta`: the client opened with `initialize`, or did not open at all.
    Legacy,
    /// 2026-07-28; `tasks` when the client declared the tasks extension on this request.
    Modern { tasks: bool },
}

impl Era {
    pub fn is_modern(self) -> bool {
        matches!(self, Self::Modern { .. })
    }
}

/// Every version this server speaks, newest first.
pub fn supported_versions() -> Vec<&'static str> {
    std::iter::once(MODERN_VERSION).chain(LEGACY_VERSIONS.iter().copied()).collect()
}

/// Reads the era of a request from its `params._meta`, or the error response for a malformed or
/// unsupported one.
pub fn request_era(id: &Value, params: Option<&Value>) -> Result<Era, Box<JsonRpcResponse>> {
    let Some(meta) = params.and_then(|p| p.get("_meta")).and_then(Value::as_object) else {
        return Ok(Era::Legacy);
    };
    let Some(version) = meta.get(META_VERSION) else {
        return Ok(Era::Legacy);
    };
    let Some(version) = version.as_str() else {
        return Err(Box::new(JsonRpcResponse::err(
            id.clone(),
            INVALID_PARAMS,
            format!("`_meta.{META_VERSION}` must be a string"),
        )));
    };
    if version != MODERN_VERSION {
        let mut resp = JsonRpcResponse::err(
            id.clone(),
            UNSUPPORTED_PROTOCOL_VERSION,
            "Unsupported protocol version",
        );
        if let Some(error) = resp.error.as_mut() {
            error.data = Some(json!({ "supported": supported_versions(), "requested": version }));
        }
        return Err(Box::new(resp));
    }
    let Some(caps) = meta.get(META_CLIENT_CAPS).and_then(Value::as_object) else {
        return Err(Box::new(JsonRpcResponse::err(
            id.clone(),
            INVALID_PARAMS,
            format!("`_meta.{META_CLIENT_CAPS}` is required with protocol {MODERN_VERSION}"),
        )));
    };
    let tasks = caps
        .get("extensions")
        .and_then(Value::as_object)
        .is_some_and(|ext| ext.contains_key(TASKS_EXTENSION));
    Ok(Era::Modern { tasks })
}

/// The version `initialize` answers with: the one asked for when this server speaks it, else the
/// newest legacy one (the client then decides whether it can go on).
pub fn negotiate_legacy(requested: Option<&str>) -> &'static str {
    requested
        .and_then(|asked| LEGACY_VERSIONS.iter().copied().find(|v| *v == asked))
        .unwrap_or(LEGACY_VERSIONS[0])
}

/// `{ name, version }` of this server.
pub fn server_info() -> Value {
    json!({ "name": "anvil-mcp", "version": env!("CARGO_PKG_VERSION") })
}

/// Server capabilities; the tasks and skills extensions, which the older revisions do not define,
/// are offered to modern clients only.
pub fn capabilities(era: Era) -> Value {
    if era.is_modern() {
        json!({
            "tools": {},
            "resources": {},
            "extensions": { TASKS_EXTENSION: {}, skills::EXTENSION: {} }
        })
    } else {
        json!({ "tools": { "listChanged": false } })
    }
}

/// The `server/discover` result of the Anvil server.
pub fn discover_result(instructions: &str) -> Value {
    let mut result = discover_result_for(server_info(), capabilities(Era::Modern { tasks: true }));
    result["instructions"] = json!(instructions);
    result
}

/// The `server/discover` result of a server with this identity and these capabilities.
pub fn discover_result_for(info: Value, capabilities: Value) -> Value {
    json!({
        "resultType": "complete",
        "supportedVersions": supported_versions(),
        "capabilities": capabilities,
        "ttlMs": LIST_TTL_MS,
        "cacheScope": "public",
        "_meta": { META_SERVER_INFO: info }
    })
}

/// Adds what a modern result must carry: `resultType` (`complete` unless set) and the server's
/// identity. Legacy results are returned unchanged.
pub fn finish_result(era: Era, mut result: Value) -> Value {
    if era.is_modern()
        && let Some(obj) = result.as_object_mut()
    {
        obj.entry("resultType").or_insert_with(|| json!("complete"));
        let meta = obj.entry("_meta").or_insert_with(|| json!({}));
        if let Some(meta) = meta.as_object_mut() {
            meta.insert(META_SERVER_INFO.to_owned(), server_info());
        }
    }
    result
}

/// A `tools/list` result: modern clients also get the cache hints.
pub fn tools_list_result(era: Era, tools: Vec<Value>) -> Value {
    cacheable_result(era, json!({ "tools": tools }))
}

/// A result that only changes with the binary: modern clients are told how long to keep it.
pub fn cacheable_result(era: Era, mut result: Value) -> Value {
    if era.is_modern() {
        result["ttlMs"] = json!(LIST_TTL_MS);
        result["cacheScope"] = json!("public");
    }
    finish_result(era, result)
}
