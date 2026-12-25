//! MCP over standard input and output: JSON-RPC 2.0 messages, one per line.
//!
//! The server speaks two kinds of revision, and each request says which it
//! is. One that carries the protocol version in its `_meta` is of revision
//! 2026-07-28 and is answered by `modern`, with no handshake. Any other is
//! of revision 2025-11-25, the last with the `initialize` handshake, as its
//! specification pages say (basic, lifecycle, transports, ping, tools), and
//! is answered here. Both reach the same tools and the one session, which
//! belongs to the process and not to either revision.

use std::io::{self, BufRead, Write};

use offhand_core::error::Error;
use offhand_core::platform::Platform;
use offhand_core::text::{printable, shorten};
use serde_json::{Map, Value, json};

use super::holder::Holder;
use super::{fit, modern, picture, read_only, tools};

/// The revisions with a handshake that this server speaks, newest first.
/// The older one differs in nothing this server sends or reads.
pub const LEGACY: [&str; 2] = ["2025-11-25", "2025-06-18"];

/// The most bytes one message may hold, its line break not counted in one
/// that comes in and counted in one that goes out. It is fixed and no
/// setting: MCP gives a client no way to ask how long a message may be, so
/// it can only be written down, as `README.md` does.
pub const MESSAGE_BYTES: usize = 1 << 20;

/// The most characters of a method or tool name an error repeats.
const NAME_CHARS: usize = 80;

// The JSON-RPC 2.0 error codes.
const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
pub const METHOD_NOT_FOUND: i64 = -32601;
pub const INVALID_PARAMS: i64 = -32602;
/// A server that broke down over a request, or cannot send what came of it.
pub const INTERNAL_ERROR: i64 = -32603;

/// Why a request gets an error and no result: a JSON-RPC code, a sentence,
/// and what else the code is defined to carry.
pub struct Refusal {
    pub code: i64,
    pub message: String,
    pub data: Option<Value>,
}

pub fn refuse(code: i64, message: impl Into<String>) -> Refusal {
    Refusal {
        code,
        message: message.into(),
        data: None,
    }
}

/// A line longer than `MESSAGE_BYTES`.
struct TooLong;

/// A request, which is owed one reply.
pub struct Request {
    pub id: Value,
    pub method: String,
    pub params: Map<String, Value>,
}

/// The screen a request is answered from, or why this machine has none to
/// offer.
pub type Screen<'a> = Result<&'a mut dyn Platform, &'a Error>;

/// Answers the messages on `input` one at a time, each with at most one
/// line on `output`, until `input` ends. Nothing a message holds ends the
/// loop.
pub fn serve(
    input: &mut dyn BufRead,
    output: &mut dyn Write,
    mut platform: Result<&mut dyn Platform, &Error>,
    holder: &mut Holder,
) -> io::Result<()> {
    let mut initialized = false;
    while let Some(request) = next(input)? {
        let reply = request.map_or_else(
            |reply| reply,
            |request| respond(request, &mut initialized, holder, lent(&mut platform)),
        );
        write(output, &reply)?;
    }
    Ok(())
}

/// `platform`, for one use of it.
fn lent<'a>(platform: &'a mut Result<&mut dyn Platform, &Error>) -> Screen<'a> {
    match platform {
        Ok(platform) => Ok(&mut **platform),
        Err(error) => Err(*error),
    }
}

/// Writes one message, on one line and no longer than a message may be.
pub fn write(output: &mut dyn Write, message: &Value) -> io::Result<()> {
    writeln!(output, "{}", fit::line(message))?;
    output.flush()
}

/// The next request on `input`, or the reply to a message that is none and
/// is answered all the same. None when the input has ended.
pub fn next(input: &mut dyn BufRead) -> io::Result<Option<Result<Request, Value>>> {
    while let Some(line) = read_line(input)? {
        let read = match line {
            Ok(line) => read(&line),
            // The id was not read, so the error carries none.
            Err(TooLong) => Some(Err(failure(
                None,
                refuse(
                    INVALID_REQUEST,
                    format!("a message may hold at most {MESSAGE_BYTES} bytes"),
                ),
            ))),
        };
        if read.is_some() {
            return Ok(read);
        }
    }
    Ok(None)
}

/// The next line without its line break. None when the input has ended.
/// A line that is too long is read to its end and dropped, so the next
/// message starts where it should.
fn read_line(input: &mut dyn BufRead) -> io::Result<Option<Result<Vec<u8>, TooLong>>> {
    let mut line = Vec::new();
    // Two bytes more than a message may hold: a line break of either kind,
    // or the proof that the line is too long.
    let most = u64::try_from(MESSAGE_BYTES).map_or(u64::MAX, |most| most.saturating_add(2));
    if io::Read::take(&mut *input, most).read_until(b'\n', &mut line)? == 0 {
        return Ok(None);
    }
    let whole = line.pop_if(|last| *last == b'\n').is_some();
    line.pop_if(|last| *last == b'\r');
    if line.len() <= MESSAGE_BYTES {
        return Ok(Some(Ok(line)));
    }
    if !whole {
        input.skip_until(b'\n')?;
    }
    Ok(Some(Err(TooLong)))
}

/// The request in one message, or the reply to one that is no request.
/// None for a notification, for a response and for a blank line: none of
/// them is answered.
pub fn read(line: &[u8]) -> Option<Result<Request, Value>> {
    if line.iter().all(u8::is_ascii_whitespace) {
        return None;
    }
    let refused = |id, code, message| Some(Err(failure(id, refuse(code, message))));
    let parsed = std::str::from_utf8(line)
        .ok()
        .and_then(|text| serde_json::from_str(text).ok());
    let Some(message) = parsed else {
        return refused(None, PARSE_ERROR, "the message is not JSON in UTF-8");
    };
    let Value::Object(mut message) = message else {
        return refused(None, INVALID_REQUEST, "a message is one JSON object");
    };
    let id = match message.remove("id") {
        None => None,
        Some(id) if id.is_string() || id.is_number() => Some(id),
        Some(_) => return refused(None, INVALID_REQUEST, "`id` must be a string or a number"),
    };
    if message.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return refused(id, INVALID_REQUEST, "`jsonrpc` must be \"2.0\"");
    }
    let Some(Value::String(method)) = message.remove("method") else {
        // A response answers a request, and this server sends none.
        let response = message.contains_key("result") || message.contains_key("error");
        return (!response)
            .then(|| refused(id, INVALID_REQUEST, "`method` must be a string"))
            .flatten();
    };
    // A message with no id is a notification, which is never answered.
    let id = id?;
    let params = match message.remove("params") {
        None => Map::new(),
        Some(Value::Object(params)) => params,
        Some(_) => return refused(Some(id), INVALID_PARAMS, "`params` must be an object"),
    };
    Some(Ok(Request { id, method, params }))
}

/// The reply to one request.
pub fn respond(
    request: Request,
    initialized: &mut bool,
    holder: &mut Holder,
    mut platform: Screen<'_>,
) -> Value {
    let Request { id, method, params } = request;
    // Lent to the request, and after it to the picture its reply is owed.
    match result(&method, params, initialized, holder, lent(&mut platform)) {
        Ok(result) => {
            let mut reply = json!({ "jsonrpc": "2.0", "id": id, "result": result });
            // Last, so that the picture gets what the whole reply leaves.
            picture::add(&mut reply, holder, platform);
            reply
        }
        Err(refusal) => failure(Some(id), refusal),
    }
}

/// The result of one request. How it opens says which revision answers it:
/// `initialize` is the handshake of the older ones whatever else it holds,
/// and the protocol version in `_meta` is the mark of 2026-07-28. Of the
/// rest, only `ping` is answered before `initialize`.
fn result(
    method: &str,
    params: Map<String, Value>,
    initialized: &mut bool,
    holder: &mut Holder,
    platform: Screen<'_>,
) -> Result<Value, Refusal> {
    if method != "initialize" && modern::marks(&params) {
        return modern::request(method, params, holder, platform);
    }
    match method {
        "initialize" => {
            let result = initialize(&params, initialized)?;
            introduce(params.get("clientInfo"), holder);
            Ok(result)
        }
        "ping" => Ok(json!({})),
        // Only 2026-07-28 has it, and there the version is required.
        "server/discover" => Err(refuse(
            INVALID_PARAMS,
            format!("`server/discover` needs `{}` in `_meta`", modern::VERSION),
        )),
        "tools/list" | "tools/call" if !*initialized => {
            Err(refuse(INVALID_REQUEST, "send `initialize` first"))
        }
        "tools/list" => Ok(tools::offered(holder)),
        "tools/call" => call(params, holder, platform),
        other => Err(unknown_method(other)),
    }
}

pub fn unknown_method(method: &str) -> Refusal {
    refuse(
        METHOD_NOT_FOUND,
        format!("unknown method `{}`", named(method)),
    )
}

/// Agrees on a revision: the one the client asked for when this server
/// speaks it, and otherwise the newest this server speaks.
fn initialize(params: &Map<String, Value>, initialized: &mut bool) -> Result<Value, Refusal> {
    if *initialized {
        return Err(refuse(INVALID_REQUEST, "`initialize` was already answered"));
    }
    let Some(asked) = params.get("protocolVersion").and_then(Value::as_str) else {
        return Err(refuse(
            INVALID_PARAMS,
            "`initialize` needs `protocolVersion`, a string",
        ));
    };
    let revision = if LEGACY.contains(&asked) {
        asked
    } else {
        LEGACY[0]
    };
    *initialized = true;
    Ok(json!({
        "protocolVersion": revision,
        "capabilities": { "tools": {} },
        "serverInfo": server_info(),
    }))
}

/// Tells the list of agents what the client calls itself, as both kinds of
/// revision state it: `info` is its name and version. The list shortens it.
pub fn introduce(info: Option<&Value>, holder: &Holder) {
    if let Some(name) = info.and_then(|info| info["name"].as_str()) {
        holder.client(name);
    }
}

/// This server's name and version, as both kinds of revision state them.
pub fn server_info() -> Value {
    json!({ "name": "offhand", "version": env!("CARGO_PKG_VERSION") })
}

/// `tools/call`. A tool that fails is a result that says so; only a call
/// that names no tool this server offers is an error, which on a read-only
/// server says that it is one.
pub fn call(
    mut params: Map<String, Value>,
    holder: &mut Holder,
    platform: Result<&mut dyn Platform, &Error>,
) -> Result<Value, Refusal> {
    let Some(Value::String(name)) = params.remove("name") else {
        return Err(refuse(
            INVALID_PARAMS,
            "`tools/call` needs `name`, a string",
        ));
    };
    let arguments = match params.remove("arguments") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(arguments)) => arguments,
        Some(_) => return Err(refuse(INVALID_PARAMS, "`arguments` must be an object")),
    };
    let note = read_only::note(holder.is_read_only());
    tools::call(&name, arguments, holder, platform).ok_or_else(|| {
        refuse(
            INVALID_PARAMS,
            format!("unknown tool `{}`{note}", named(&name)),
        )
    })
}

/// A name the caller sent, short and safe to repeat in an error.
pub fn named(name: &str) -> String {
    printable(&shorten(name, NAME_CHARS))
}

/// An error response. `id` is None when the request's id could not be read.
pub fn failure(id: Option<Value>, refusal: Refusal) -> Value {
    let mut error = Map::new();
    error.insert("code".to_owned(), refusal.code.into());
    error.insert("message".to_owned(), refusal.message.into());
    if let Some(data) = refusal.data {
        error.insert("data".to_owned(), data);
    }
    let mut reply = Map::new();
    reply.insert("jsonrpc".to_owned(), "2.0".into());
    if let Some(id) = id {
        reply.insert("id".to_owned(), id);
    }
    reply.insert("error".to_owned(), Value::Object(error));
    Value::Object(reply)
}
