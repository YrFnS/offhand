//! A scripted MCP client for the tests: it feeds a server its whole input
//! from a byte buffer and reads back every line the server wrote.

use offhand_core::config::Config;
use offhand_core::error::Error;
use offhand_core::modes::Mode;
use offhand_core::platform::Platform;
use offhand_core::platform::fake::FakePlatform;
use serde_json::{Value, json};

use super::holder::Holder;
use super::protocol::serve;
use crate::test_desktop::desktop;

/// A request.
pub fn request(id: impl Into<Value>, method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id.into(), "method": method, "params": params })
}

/// The default config, but for a session that may have one window.
pub fn one_window() -> Config {
    let mut config = Config::default();
    config.limits.session_windows = 1;
    config
}

/// The request a client opens with, as id 0.
pub fn hello() -> Value {
    let params = json!({
        "protocolVersion": "2025-11-25",
        "capabilities": {},
        "clientInfo": { "name": "test", "version": "0" },
    });
    request(0, "initialize", params)
}

/// A request of revision 2026-07-28: `params`, an object, with the `_meta`
/// every such request carries.
pub fn modern(id: impl Into<Value>, method: &str, mut params: Value) -> Value {
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientInfo": { "name": "test", "version": "0" },
        "io.modelcontextprotocol/clientCapabilities": {},
    });
    request(id, method, params)
}

/// Checks that `reply` is an error response with `code` and returns its
/// message.
pub fn refused(reply: &Value, code: i64) -> &str {
    assert_eq!(reply["jsonrpc"], "2.0", "{reply}");
    assert_eq!(reply["error"]["code"], code, "{reply}");
    assert!(reply.get("result").is_none(), "{reply}");
    reply["error"]["message"].as_str().unwrap()
}

/// The text of the one piece of content in a tool's result.
pub fn text(reply: &Value) -> &str {
    reply["result"]["content"][0]["text"].as_str().unwrap()
}

/// Feeds `input` to a new server and returns every line it wrote. Each
/// must be one JSON value, which is what keeps a reply on one line.
pub fn exchange(
    platform: Result<&mut dyn Platform, &Error>,
    mode: Mode,
    config: &Config,
    mut input: &[u8],
) -> Vec<Value> {
    let mut holder = Holder::new(mode, config).unwrap();
    let mut output = Vec::new();
    serve(&mut input, &mut output, platform, &mut holder).unwrap();
    let output = String::from_utf8(output).unwrap();
    assert!(output.is_empty() || output.ends_with('\n'), "{output:?}");
    output
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// Sends `messages`, one per line, to a new server in background mode with
/// the default config.
pub fn replies(platform: &mut FakePlatform, messages: &[Value]) -> Vec<Value> {
    let input: String = messages
        .iter()
        .map(|message| format!("{message}\n"))
        .collect();
    exchange(
        Ok(platform),
        Mode::Background,
        &Config::default(),
        input.as_bytes(),
    )
}

/// Opens a session and calls each tool with its arguments. Returns the
/// text of each result and whether it reports a failure.
///
/// A result here is its text and nothing else, so no `observe` adds a
/// picture of its own accord, however little the scripted window holds:
/// `picture_tests` has the calls that get one.
pub fn calls_on(
    platform: Result<&mut dyn Platform, &Error>,
    mode: Mode,
    config: &Config,
    calls: &[(&str, Value)],
) -> Vec<(String, bool)> {
    let mut config = config.clone();
    config.screenshot.few_elements = 0;
    let config = &config;
    let mut input = format!("{}\n", hello());
    for (id, (name, arguments)) in calls.iter().enumerate() {
        let params = json!({ "name": name, "arguments": arguments });
        input.push_str(&format!("{}\n", request(id + 1, "tools/call", params)));
    }
    let replies = exchange(platform, mode, config, input.as_bytes());
    assert_eq!(replies.len(), calls.len() + 1, "{replies:?}");
    replies[1..]
        .iter()
        .map(|reply| {
            let content = reply["result"]["content"].as_array().unwrap();
            assert_eq!(content.len(), 1, "{reply}");
            assert_eq!(content[0]["type"], "text", "{reply}");
            let failed = reply["result"]["isError"].as_bool().unwrap();
            (content[0]["text"].as_str().unwrap().to_owned(), failed)
        })
        .collect()
}

/// `calls_on` with the default config.
pub fn calls(
    platform: &mut FakePlatform,
    mode: Mode,
    calls: &[(&str, Value)],
) -> Vec<(String, bool)> {
    calls_on(Ok(platform), mode, &Config::default(), calls)
}

pub const BACKGROUND: Mode = Mode::Background;

/// The call most tests open with: it binds the session to the mail window.
pub fn observe_mail() -> (&'static str, Value) {
    ("observe", json!({ "app": "mail" }))
}

pub fn act(snapshot: u64, commands: &str) -> (&'static str, Value) {
    ("act", json!({ "snapshot": snapshot, "commands": commands }))
}

/// A result that reports a failure with exactly this text.
pub fn failed(text: &str) -> (String, bool) {
    (text.to_owned(), true)
}

pub fn passed(text: &str) -> (String, bool) {
    (text.to_owned(), false)
}

/// How `act` ends its answer when the window reads as snapshot `number`.
pub fn holds(number: u64) -> String {
    format!("\nsnapshot {number} still holds: the window reads as before")
}

/// A result of `act` that passed with exactly this text and then, having
/// acted, looked at a screen that does not change: the fake's, as often as
/// the default config allows. Snapshot 1 is the current one.
pub fn acted(text: &str) -> (String, bool) {
    let looked = "no screen change seen in 3 looks";
    passed(&format!("{text}\n{looked}{}", holds(1)))
}

/// The text of the failure that `arguments` end `tool` in, on the mail
/// window after one `observe`.
pub fn failure(tool: &str, arguments: Value) -> String {
    let out = calls(
        &mut desktop(),
        BACKGROUND,
        &[observe_mail(), (tool, arguments)],
    );
    assert!(out[1].1, "{out:?}");
    out[1].0.clone()
}
