//! MCP over standard input and output: JSON-RPC 2.0 messages, one per line.
//!
//! This is revision 2025-11-25 of the protocol, the last with the
//! `initialize` handshake, as its specification pages say (basic, lifecycle,
//! transports, ping, tools). Revision 2026-07-28 has no handshake: its
//! clients ask `server/discover` first and fall back to `initialize` when
//! that is answered with an error, as it is here.

use std::io::{self, BufRead, Write};

use offhand_core::error::Error;
use offhand_core::platform::Platform;
use offhand_core::text::{printable, shorten};
use serde_json::{Map, Value, json};

use super::holder::Holder;
use super::tools;

/// The revisions this server speaks, newest first. The older one differs
/// in nothing this server sends or reads.
const REVISIONS: [&str; 2] = ["2025-11-25", "2025-06-18"];

/// The most bytes one incoming message may hold.
// shortcut: one fixed size; make it a `[limits]` setting when the config
// next gains keys.
pub const MESSAGE_BYTES: usize = 1 << 20;

/// The most characters of a method or tool name an error repeats.
const NAME_CHARS: usize = 80;

// The JSON-RPC 2.0 error codes.
const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

/// Why a request gets an error and no result: a JSON-RPC code and a
/// sentence.
type Refusal = (i64, String);

/// A line longer than `MESSAGE_BYTES`.
struct TooLong;

/// Answers the messages on `input` one at a time, each with at most one
/// line on `output`, until `input` ends. Nothing a message holds ends the
/// loop. `platform` is the screen, or why this machine has none to offer.
pub fn serve(
    input: &mut dyn BufRead,
    output: &mut dyn Write,
    mut platform: Result<&mut dyn Platform, &Error>,
    holder: &mut Holder,
) -> io::Result<()> {
    let mut initialized = false;
    while let Some(line) = read_line(input)? {
        let reply = match line {
            Ok(line) => {
                // Lent anew for each message.
                let platform: Result<&mut dyn Platform, &Error> = match &mut platform {
                    Ok(platform) => Ok(&mut **platform),
                    Err(error) => Err(*error),
                };
                answer(&line, &mut initialized, holder, platform)
            }
            // The id was not read, so the error carries none.
            Err(TooLong) => Some(failure(
                None,
                INVALID_REQUEST,
                &format!("a message may hold at most {MESSAGE_BYTES} bytes"),
            )),
        };
        if let Some(reply) = reply {
            // `Value` prints as one line: JSON escapes a new line in a string.
            writeln!(output, "{reply}")?;
            output.flush()?;
        }
    }
    Ok(())
}

/// The next line without its line break. None when the input has ended.
/// A line that is too long is read to its end and dropped, so the next
/// message starts where it should.
fn read_line(input: &mut dyn BufRead) -> io::Result<Option<Result<Vec<u8>, TooLong>>> {
    let mut line = Vec::new();
    // One byte more than a message may hold: the line break, or the proof
    // that the line is too long.
    let most = u64::try_from(MESSAGE_BYTES).map_or(u64::MAX, |most| most.saturating_add(1));
    if io::Read::take(&mut *input, most).read_until(b'\n', &mut line)? == 0 {
        return Ok(None);
    }
    if line.last() == Some(&b'\n') {
        line.pop();
    } else if line.len() > MESSAGE_BYTES {
        input.skip_until(b'\n')?;
        return Ok(Some(Err(TooLong)));
    }
    Ok(Some(Ok(line)))
}

/// The reply to one message. None for a notification, for a response and
/// for a blank line: none of them is answered.
fn answer(
    line: &[u8],
    initialized: &mut bool,
    holder: &mut Holder,
    platform: Result<&mut dyn Platform, &Error>,
) -> Option<Value> {
    if line.iter().all(u8::is_ascii_whitespace) {
        return None;
    }
    let parsed = std::str::from_utf8(line)
        .ok()
        .and_then(|text| serde_json::from_str(text).ok());
    let Some(message) = parsed else {
        return Some(failure(
            None,
            PARSE_ERROR,
            "the message is not JSON in UTF-8",
        ));
    };
    let Value::Object(mut message) = message else {
        return Some(failure(
            None,
            INVALID_REQUEST,
            "a message is one JSON object",
        ));
    };
    let id = match message.remove("id") {
        None => None,
        Some(id) if id.is_string() || id.is_number() => Some(id),
        Some(_) => {
            return Some(failure(
                None,
                INVALID_REQUEST,
                "`id` must be a string or a number",
            ));
        }
    };
    if message.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Some(failure(id, INVALID_REQUEST, "`jsonrpc` must be \"2.0\""));
    }
    let Some(Value::String(method)) = message.remove("method") else {
        // A response answers a request, and this server sends none.
        let response = message.contains_key("result") || message.contains_key("error");
        return (!response).then(|| failure(id, INVALID_REQUEST, "`method` must be a string"));
    };
    // A message with no id is a notification, which is never answered.
    let id = id?;
    let result = match message.remove("params") {
        None => request(&method, Map::new(), initialized, holder, platform),
        Some(Value::Object(params)) => request(&method, params, initialized, holder, platform),
        Some(_) => Err((INVALID_PARAMS, "`params` must be an object".to_owned())),
    };
    Some(match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, message)) => failure(Some(id), code, &message),
    })
}

/// The result of one request. Only `ping` is answered before `initialize`.
fn request(
    method: &str,
    params: Map<String, Value>,
    initialized: &mut bool,
    holder: &mut Holder,
    platform: Result<&mut dyn Platform, &Error>,
) -> Result<Value, Refusal> {
    match method {
        "initialize" => initialize(&params, initialized),
        "ping" => Ok(json!({})),
        "tools/list" | "tools/call" if !*initialized => {
            Err((INVALID_REQUEST, "send `initialize` first".to_owned()))
        }
        "tools/list" => Ok(tools::list()),
        "tools/call" => call(params, holder, platform),
        other => Err((
            METHOD_NOT_FOUND,
            format!("unknown method `{}`", named(other)),
        )),
    }
}

/// Agrees on a revision: the one the client asked for when this server
/// speaks it, and otherwise the newest this server speaks.
fn initialize(params: &Map<String, Value>, initialized: &mut bool) -> Result<Value, Refusal> {
    if *initialized {
        return Err((
            INVALID_REQUEST,
            "`initialize` was already answered".to_owned(),
        ));
    }
    let Some(asked) = params.get("protocolVersion").and_then(Value::as_str) else {
        return Err((
            INVALID_PARAMS,
            "`initialize` needs `protocolVersion`, a string".to_owned(),
        ));
    };
    let revision = if REVISIONS.contains(&asked) {
        asked
    } else {
        REVISIONS[0]
    };
    *initialized = true;
    Ok(json!({
        "protocolVersion": revision,
        "capabilities": { "tools": {} },
        "serverInfo": { "name": "offhand", "version": env!("CARGO_PKG_VERSION") },
    }))
}

/// `tools/call`. A tool that fails is a result that says so; only a call
/// that names no tool of ours is an error.
fn call(
    mut params: Map<String, Value>,
    holder: &mut Holder,
    platform: Result<&mut dyn Platform, &Error>,
) -> Result<Value, Refusal> {
    let Some(Value::String(name)) = params.remove("name") else {
        return Err((
            INVALID_PARAMS,
            "`tools/call` needs `name`, a string".to_owned(),
        ));
    };
    let arguments = match params.remove("arguments") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(arguments)) => arguments,
        Some(_) => return Err((INVALID_PARAMS, "`arguments` must be an object".to_owned())),
    };
    tools::call(&name, arguments, holder, platform)
        .ok_or_else(|| (INVALID_PARAMS, format!("unknown tool `{}`", named(&name))))
}

/// A name the caller sent, short and safe to repeat in an error.
fn named(name: &str) -> String {
    printable(&shorten(name, NAME_CHARS))
}

/// An error response. `id` is None when the request's id could not be read.
fn failure(id: Option<Value>, code: i64, message: &str) -> Value {
    let mut reply = Map::new();
    reply.insert("jsonrpc".to_owned(), "2.0".into());
    if let Some(id) = id {
        reply.insert("id".to_owned(), id);
    }
    reply.insert(
        "error".to_owned(),
        json!({ "code": code, "message": message }),
    );
    Value::Object(reply)
}
