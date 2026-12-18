use offhand_core::config::Config;
use offhand_core::modes::Mode;
use serde_json::{Value, json};

use super::protocol::MESSAGE_BYTES;
use super::test_client::{exchange, hello, replies, request};
use crate::test_desktop::desktop;

const PING: &str = r#"{"jsonrpc":"2.0","id":7,"method":"ping"}"#;

/// The replies to the bytes `input`, which need not be messages at all.
fn raw(input: &[u8]) -> Vec<Value> {
    exchange(
        Ok(&mut desktop()),
        Mode::Background,
        &Config::default(),
        input,
    )
}

fn talk(messages: &[Value]) -> Vec<Value> {
    replies(&mut desktop(), messages)
}

fn status(id: u32) -> Value {
    request(id, "tools/call", json!({ "name": "status" }))
}

fn text(reply: &Value) -> &str {
    reply["result"]["content"][0]["text"].as_str().unwrap()
}

/// Checks that `reply` is an error response with `code` and returns its
/// message.
fn refused(reply: &Value, code: i64) -> &str {
    assert_eq!(reply["jsonrpc"], "2.0", "{reply}");
    assert_eq!(reply["error"]["code"], code, "{reply}");
    assert!(reply.get("result").is_none(), "{reply}");
    reply["error"]["message"].as_str().unwrap()
}

#[test]
fn the_lifecycle_in_order() {
    let out = talk(&[
        hello(),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        request(1, "tools/list", json!({})),
        request(2, "ping", json!({})),
        json!({ "jsonrpc": "2.0", "id": "three", "method": "tools/call", "params": { "name": "status" } }),
    ]);
    let hello = json!({
        "jsonrpc": "2.0",
        "id": 0,
        "result": {
            "protocolVersion": "2025-11-25",
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "offhand", "version": env!("CARGO_PKG_VERSION") },
        },
    });
    // The notification got no line of its own.
    assert_eq!(out.len(), 4, "{out:?}");
    assert_eq!(out[0], hello);
    assert_eq!(out[1]["id"], 1);
    assert_eq!(out[1]["result"]["tools"].as_array().unwrap().len(), 5);
    assert_eq!(out[2], json!({ "jsonrpc": "2.0", "id": 2, "result": {} }));
    assert_eq!(out[3]["id"], "three");
    assert_eq!(out[3]["result"]["isError"], false);
}

#[test]
fn before_initialize_only_ping_is_answered() {
    let out = talk(&[
        request(1, "tools/list", json!({})),
        request(2, "tools/call", json!({ "name": "stop" })),
        request(3, "ping", json!({})),
        hello(),
        status(4),
        hello(),
    ]);
    assert_eq!(refused(&out[0], -32600), "send `initialize` first");
    assert_eq!(out[0]["id"], 1);
    assert_eq!(refused(&out[1], -32600), "send `initialize` first");
    assert_eq!(out[2], json!({ "jsonrpc": "2.0", "id": 3, "result": {} }));
    assert_eq!(out[3]["result"]["protocolVersion"], "2025-11-25");
    // The refused `stop` did not run.
    assert!(text(&out[4]).ends_with("\nrunning"), "{}", out[4]);
    assert_eq!(
        refused(&out[5], -32600),
        "`initialize` was already answered"
    );
}

#[test]
fn initialize_agrees_on_a_revision() {
    for (asked, agreed) in [
        ("2025-11-25", "2025-11-25"),
        ("2025-06-18", "2025-06-18"),
        ("2024-11-05", "2025-11-25"),
        ("2026-07-28", "2025-11-25"),
        ("", "2025-11-25"),
    ] {
        let params = json!({ "protocolVersion": asked, "capabilities": {} });
        let out = talk(&[request(1, "initialize", params)]);
        assert_eq!(out[0]["result"]["protocolVersion"], agreed, "{asked}");
    }
}

#[test]
fn initialize_without_a_revision_is_invalid_and_opens_nothing() {
    for params in [json!({}), json!({ "protocolVersion": 20_251_125 })] {
        let out = talk(&[
            request(1, "initialize", params),
            request(2, "tools/list", json!({})),
        ]);
        assert!(refused(&out[0], -32602).contains("protocolVersion"));
        refused(&out[1], -32600);
    }
}

#[test]
fn an_unknown_method_is_method_not_found() {
    // What a client of revision 2026-07-28 asks first. Any error sends it
    // back to `initialize`.
    let out = talk(&[
        request(1, "server/discover", json!({})),
        hello(),
        request(2, "resources/list", json!({})),
        request(
            3,
            format!("x\n\u{202e}{}", "y".repeat(500)).as_str(),
            json!({}),
        ),
    ]);
    assert_eq!(refused(&out[0], -32601), "unknown method `server/discover`");
    assert_eq!(out[0]["id"], 1);
    assert_eq!(refused(&out[2], -32601), "unknown method `resources/list`");
    // A name is repeated short, with nothing in it that could hide.
    let long = refused(&out[3], -32601);
    assert!(
        long.starts_with("unknown method `x\\u{a}\\u{202e}yyy"),
        "{long}"
    );
    assert!(long.chars().count() < 120, "{long}");
}

#[test]
fn invalid_parameters_are_refused() {
    let out = talk(&[
        hello(),
        request(1, "tools/call", json!({})),
        request(2, "tools/call", json!({ "name": 7 })),
        request(3, "tools/call", json!({ "name": "fly" })),
        request(
            4,
            "tools/call",
            json!({ "name": "status", "arguments": [1] }),
        ),
        request(5, "tools/list", json!([1])),
        request(6, "ping", json!("now")),
    ]);
    assert!(refused(&out[1], -32602).contains("`name`"));
    assert!(refused(&out[2], -32602).contains("`name`"));
    assert_eq!(refused(&out[3], -32602), "unknown tool `fly`");
    assert_eq!(refused(&out[4], -32602), "`arguments` must be an object");
    assert_eq!(refused(&out[5], -32602), "`params` must be an object");
    assert_eq!(refused(&out[6], -32602), "`params` must be an object");
    assert_eq!(out[6]["id"], 6);
}

#[test]
fn what_is_not_json_is_a_parse_error_and_the_server_reads_on() {
    let out = raw(&[&b"{oops\n"[..], b"\xff\xfe{}\n", b"[1,\n", PING.as_bytes()].concat());
    assert_eq!(out.len(), 4, "{out:?}");
    for reply in &out[..3] {
        refused(reply, -32700);
        // The id could not be read, so the error carries none.
        assert!(reply.get("id").is_none(), "{reply}");
    }
    assert_eq!(out[3], json!({ "jsonrpc": "2.0", "id": 7, "result": {} }));
}

#[test]
fn what_is_not_a_request_is_an_invalid_request() {
    let lines = [
        "[]",
        "7",
        r#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#,
        r#"{"jsonrpc":"2.0","id":[1],"method":"ping"}"#,
        r#"{"jsonrpc":"1.0","id":1,"method":"ping"}"#,
        r#"{"id":2,"method":"ping"}"#,
        r#"{"jsonrpc":"2.0","id":3}"#,
        r#"{"jsonrpc":"2.0","id":4,"method":7}"#,
    ];
    let out = raw(lines.join("\n").as_bytes());
    assert_eq!(out.len(), lines.len(), "{out:?}");
    for reply in &out {
        refused(reply, -32600);
    }
    // An id that could be read comes back.
    let ids: Vec<&Value> = out.iter().filter_map(|reply| reply.get("id")).collect();
    assert_eq!(ids, [&json!(1), &json!(2), &json!(3), &json!(4)]);
}

#[test]
fn a_notification_gets_no_answer_and_runs_no_tool() {
    let out = talk(&[
        hello(),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": 1 } }),
        json!({ "jsonrpc": "2.0", "method": "no/such/thing" }),
        json!({ "jsonrpc": "2.0", "method": "tools/call", "params": { "name": "stop" } }),
        // A response answers a request, and the server sent none.
        json!({ "jsonrpc": "2.0", "id": 9, "result": {} }),
        json!({ "jsonrpc": "2.0", "id": 9, "error": { "code": 1, "message": "no" } }),
        status(1),
    ]);
    assert_eq!(out.len(), 2, "{out:?}");
    assert_eq!(out[1]["id"], 1);
    assert!(text(&out[1]).ends_with("\nrunning"), "{}", out[1]);
}

#[test]
fn a_notification_before_initialize_gets_no_answer() {
    let input = r#"{"jsonrpc":"2.0","method":"tools/list"}"#;
    assert!(raw(input.as_bytes()).is_empty());
}

#[test]
fn a_message_over_the_size_limit_is_refused_and_the_next_is_read() {
    let mut input = vec![b' '; MESSAGE_BYTES + 1];
    input.push(b'\n');
    input.extend_from_slice(PING.as_bytes());
    let out = raw(&input);
    assert_eq!(out.len(), 2, "{out:?}");
    assert!(refused(&out[0], -32600).contains("1048576 bytes"));
    assert!(out[0].get("id").is_none());
    assert_eq!(out[1]["id"], 7);

    // Many times the limit, with no line break before the input ends.
    let out = raw(&vec![b'a'; MESSAGE_BYTES * 3]);
    assert_eq!(out.len(), 1, "{out:?}");
    refused(&out[0], -32600);
}

#[test]
fn a_message_of_exactly_the_size_limit_is_read() {
    let mut input = PING.as_bytes().to_vec();
    input.resize(MESSAGE_BYTES, b' ');
    input.push(b'\n');
    let out = raw(&input);
    assert_eq!(out, [json!({ "jsonrpc": "2.0", "id": 7, "result": {} })]);
}

#[test]
fn the_server_ends_when_its_input_does() {
    assert!(raw(b"").is_empty());
    // Blank lines are not messages.
    assert!(raw(b"\n  \r\n").is_empty());
    // The last line needs no line break, and a carriage return is not part
    // of the message.
    assert_eq!(raw(PING.as_bytes()).len(), 1);
    assert_eq!(raw(format!("{PING}\r\n{PING}\r\n").as_bytes()).len(), 2);
}
