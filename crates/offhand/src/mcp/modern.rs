//! Revision 2026-07-28 of MCP, as its specification pages say (basic,
//! versioning, stdio, discover, tools, caching). It has no handshake: every
//! request carries the protocol version and the client's capabilities in
//! its `_meta`, `server/discover` says what the server speaks, and every
//! result says its type.

use std::iter;

use offhand_core::error::Error;
use offhand_core::platform::Platform;
use serde_json::{Map, Value, json};

use super::holder::Holder;
use super::protocol::{
    INVALID_PARAMS, LEGACY, Refusal, call, introduce, named, refuse, server_info, unknown_method,
};
use super::tools;

pub const REVISION: &str = "2026-07-28";

/// The `_meta` key of a request that holds its protocol version.
pub const VERSION: &str = "io.modelcontextprotocol/protocolVersion";
/// The `_meta` key of a request that holds the client's capabilities.
const CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";
/// The `_meta` key of a request that holds the client's name and version.
const CLIENT: &str = "io.modelcontextprotocol/clientInfo";
/// The `_meta` key of a result that holds this server's name and version.
const SERVER_INFO: &str = "io.modelcontextprotocol/serverInfo";

/// The code the specification defines for a version a server does not speak.
pub const UNSUPPORTED_VERSION: i64 = -32022;

/// How long a client may keep the tool list and the `server/discover`
/// answer, in milliseconds. Both are compiled in, so nothing changes them
/// while a process runs; the hour limits how long a client that keeps its
/// copy across a restart can hold the list of an older build.
const KEEP_MS: u64 = 3_600_000;

/// Who may share a kept answer: nobody. This server works on one person's
/// screen, so nothing it sends is for a cache that serves other users.
const CACHE_SCOPE: &str = "private";

/// Whether a request is of this revision: its `_meta` names a version.
pub fn marks(params: &Map<String, Value>) -> bool {
    meta(params).is_some_and(|meta| meta.contains_key(VERSION))
}

/// The version a request of this revision names.
pub fn version(params: &Map<String, Value>) -> Option<&str> {
    meta(params)?.get(VERSION)?.as_str()
}

fn meta(params: &Map<String, Value>) -> Option<&Map<String, Value>> {
    params.get("_meta").and_then(Value::as_object)
}

/// The result of one request that `marks` says is of this revision. Nothing
/// is kept from one request for the next: each is checked on its own.
pub fn request(
    method: &str,
    params: Map<String, Value>,
    holder: &mut Holder,
    platform: Result<&mut dyn Platform, &Error>,
) -> Result<Value, Refusal> {
    admit(&params)?;
    introduce(meta(&params).and_then(|meta| meta.get(CLIENT)), holder);
    match method {
        "server/discover" => Ok(kept(json!({
            "supportedVersions": supported(),
            "capabilities": { "tools": {} },
        }))),
        "tools/list" => Ok(kept(tools::offered(holder))),
        "tools/call" => call(params, holder, platform).map(complete),
        other => Err(unknown_method(other)),
    }
}

/// Every revision this server speaks, newest first.
fn supported() -> Vec<&'static str> {
    iter::once(REVISION).chain(LEGACY).collect()
}

/// Refuses a request whose `_meta` lacks what this revision requires, or
/// names a version this path does not serve.
fn admit(params: &Map<String, Value>) -> Result<(), Refusal> {
    let field = |key: &str| meta(params).and_then(|meta| meta.get(key));
    let Some(asked) = field(VERSION).and_then(Value::as_str) else {
        return Err(refuse(
            INVALID_PARAMS,
            format!("`{VERSION}` must be a string"),
        ));
    };
    if asked != REVISION {
        return Err(Refusal {
            code: UNSUPPORTED_VERSION,
            message: "Unsupported protocol version".to_owned(),
            data: Some(json!({ "supported": supported(), "requested": named(asked) })),
        });
    }
    if !field(CAPABILITIES).is_some_and(Value::is_object) {
        return Err(refuse(
            INVALID_PARAMS,
            format!("`_meta` needs `{CAPABILITIES}`, an object"),
        ));
    }
    Ok(())
}

/// `result`, an object, as this revision wants every result: with its type,
/// which is never `input_required` here, and with this server's name.
fn complete(mut result: Value) -> Value {
    if let Value::Object(fields) = &mut result {
        let mut meta = Map::new();
        meta.insert(SERVER_INFO.to_owned(), server_info());
        fields.insert("_meta".to_owned(), Value::Object(meta));
        fields.insert("resultType".to_owned(), "complete".into());
    }
    result
}

/// A complete result that a client may keep: how long, and for whom.
fn kept(result: Value) -> Value {
    let mut result = complete(result);
    if let Value::Object(fields) = &mut result {
        fields.insert("ttlMs".to_owned(), KEEP_MS.into());
        fields.insert("cacheScope".to_owned(), CACHE_SCOPE.into());
    }
    result
}
