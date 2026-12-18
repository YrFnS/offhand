use serde_json::{Value, json};

use super::test_client::{hello, modern, refused, replies, request, text};
use crate::test_desktop::{desktop, golden};

const VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";

fn talk(messages: &[Value]) -> Vec<Value> {
    replies(&mut desktop(), messages)
}

fn call(id: u32, name: &str, arguments: Value) -> Value {
    let params = json!({ "name": name, "arguments": arguments });
    modern(id, "tools/call", params)
}

fn status(id: u32) -> Value {
    call(id, "status", json!({}))
}

/// A golden file of a result of this revision. Such a result names the
/// server's version, which is not part of the contract.
fn versioned(name: &str) -> String {
    golden(name).replace("{version}", env!("CARGO_PKG_VERSION"))
}

#[test]
fn the_discover_answer_is_a_contract_and_needs_no_handshake() {
    let out = talk(&[modern("probe", "server/discover", json!({}))]);
    assert_eq!(out[0]["id"], "probe");
    assert_eq!(
        format!("{:#}\n", out[0]["result"]),
        versioned("mcp_discover.json")
    );
}

#[test]
fn the_tools_list_answer_of_2026_07_28_is_a_contract() {
    let out = talk(&[
        modern(1, "tools/list", json!({})),
        call(2, "stop", json!({})),
        modern(3, "tools/list", json!({})),
        hello(),
        request(4, "tools/list", json!({})),
    ]);
    assert_eq!(
        format!("{:#}\n", out[0]["result"]),
        versioned("mcp_tools_list_2026_07_28.json")
    );
    // No request changes the list, and both revisions get the same tools.
    assert_eq!(out[2]["result"], out[0]["result"]);
    assert_eq!(out[4]["result"]["tools"], out[0]["result"]["tools"]);
}

#[test]
fn a_tool_is_called_with_no_handshake_and_its_result_says_its_type() {
    let out = talk(&[
        call(1, "observe", json!({ "app": "mail", "role": "button" })),
        call(2, "act", json!({ "snapshot": 1, "commands": "focus #8" })),
        status(3),
    ]);
    let server = json!({ "name": "offhand", "version": env!("CARGO_PKG_VERSION") });
    for reply in &out {
        let result = &reply["result"];
        assert_eq!(result["resultType"], "complete", "{reply}");
        assert_eq!(
            result["_meta"]["io.modelcontextprotocol/serverInfo"],
            server
        );
        // A tool's result is not for keeping.
        assert!(result.get("ttlMs").is_none(), "{reply}");
    }
    assert_eq!(out[0]["result"]["isError"], false);
    assert!(text(&out[0]).starts_with("snapshot 1\nwindow 103 "));
    // A tool that fails is a complete result too, and not an error.
    assert_eq!(out[1]["result"]["isError"], true);
    assert!(text(&out[1]).contains("unsupported: #8 cannot take focus"));
    assert!(text(&out[2]).ends_with("\nsnapshot 1\nrunning"));
}

#[test]
fn a_version_this_server_does_not_speak_is_refused_with_those_it_does() {
    for asked in ["1900-01-01", "2027-01-01", "2025-11-25", ""] {
        for (method, params) in [
            ("server/discover", json!({})),
            ("tools/list", json!({})),
            ("tools/call", json!({ "name": "stop" })),
            ("no/such/method", json!({})),
        ] {
            let mut message = modern(1, method, params);
            message["params"]["_meta"][VERSION] = asked.into();
            let out = talk(&[message, status(2)]);
            assert_eq!(
                refused(&out[0], -32022),
                "Unsupported protocol version",
                "{asked} {method}"
            );
            let data = json!({
                "supported": ["2026-07-28", "2025-11-25", "2025-06-18"],
                "requested": asked,
            });
            assert_eq!(out[0]["error"]["data"], data);
            assert_eq!(out[0]["id"], 1);
            // The refused `stop` did not run.
            assert!(text(&out[1]).ends_with("\nrunning"), "{}", out[1]);
        }
    }
    // What is repeated of a version is short, with nothing that could hide.
    let mut message = modern(1, "server/discover", json!({}));
    message["params"]["_meta"][VERSION] = format!("1\n\u{202e}{}", "9".repeat(500)).into();
    let out = talk(&[message]);
    let requested = out[0]["error"]["data"]["requested"].as_str().unwrap();
    assert!(requested.starts_with("1\\u{a}\\u{202e}999"), "{requested}");
    assert!(requested.chars().count() < 100, "{requested}");
}

#[test]
fn a_request_must_carry_its_version_and_its_capabilities() {
    let stop = |id: u32, meta: Value| {
        let params = json!({ "name": "stop", "_meta": meta });
        request(id, "tools/call", params)
    };
    let out = talk(&[
        // The one method the older revisions never had: with no version it
        // is malformed, not theirs.
        request(1, "server/discover", json!({})),
        request(
            2,
            "server/discover",
            json!({ "_meta": { CAPABILITIES: {} } }),
        ),
        stop(3, json!({ VERSION: 20_260_728, CAPABILITIES: {} })),
        stop(4, json!({ VERSION: "2026-07-28" })),
        stop(5, json!({ VERSION: "2026-07-28", CAPABILITIES: [] })),
        // A notification is never answered, whatever it carries.
        json!({ "jsonrpc": "2.0", "method": "tools/call", "params": modern(0, "", json!({ "name": "stop" }))["params"] }),
        status(6),
    ]);
    assert_eq!(out.len(), 6, "{out:?}");
    for reply in &out[..2] {
        assert!(refused(reply, -32602).contains(VERSION), "{reply}");
    }
    assert!(refused(&out[2], -32602).contains(VERSION));
    assert!(refused(&out[3], -32602).contains(CAPABILITIES));
    assert!(refused(&out[4], -32602).contains(CAPABILITIES));
    // None of the refused calls ran.
    assert!(text(&out[5]).ends_with("\nrunning"), "{}", out[5]);
}

#[test]
fn what_2026_07_28_does_not_have_is_an_unknown_method() {
    let out = talk(&[
        modern(1, "ping", json!({})),
        modern(2, "subscriptions/listen", json!({ "notifications": {} })),
        modern(3, "resources/list", json!({})),
        call(4, "fly", json!({})),
        modern(5, "tools/call", json!({})),
    ]);
    assert_eq!(refused(&out[0], -32601), "unknown method `ping`");
    assert_eq!(
        refused(&out[1], -32601),
        "unknown method `subscriptions/listen`"
    );
    assert_eq!(refused(&out[2], -32601), "unknown method `resources/list`");
    assert_eq!(refused(&out[3], -32602), "unknown tool `fly`");
    assert!(refused(&out[4], -32602).contains("`name`"));
}

#[test]
fn one_connection_may_speak_both_revisions_to_the_one_session() {
    let old_status = |id: u32| request(id, "tools/call", json!({ "name": "status" }));
    let mut handshake = hello();
    handshake["params"]["_meta"] = json!({ VERSION: "2026-07-28", CAPABILITIES: {} });
    let out = talk(&[
        // 2026-07-28 first, with no handshake. It binds the session's window.
        call(1, "observe", json!({ "app": "mail" })),
        // The older revisions still need theirs.
        old_status(2),
        // `initialize` is that handshake, whatever its `_meta` says.
        handshake,
        old_status(3),
        request(4, "tools/call", json!({ "name": "stop" })),
        status(5),
        request(6, "ping", json!({})),
        call(7, "observe", json!({ "window": 101 })),
    ]);
    assert_eq!(out[0]["result"]["resultType"], "complete");
    assert_eq!(refused(&out[1], -32600), "send `initialize` first");
    assert_eq!(out[2]["result"]["protocolVersion"], "2025-11-25");
    // The older revisions see the window the newer one bound, in a result
    // of their own shape.
    assert!(text(&out[3]).contains("\nwindow 103 "), "{}", out[3]);
    assert!(text(&out[3]).ends_with("\nsnapshot 1\nrunning"));
    assert!(out[3]["result"].get("resultType").is_none(), "{}", out[3]);
    // And the newer one sees the stop the older one asked for.
    assert_eq!(text(&out[4]), "stopped");
    assert!(text(&out[5]).ends_with("stopped by the caller; resume lifts it"));
    assert_eq!(out[6], json!({ "jsonrpc": "2.0", "id": 6, "result": {} }));
    assert_eq!(out[7]["result"]["isError"], true);
    assert!(text(&out[7]).starts_with("refused: the session is stopped"));
}
