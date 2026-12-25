//! No reply is longer than a message may be, whatever fills it, and a
//! message of just that size is read with either line break.

use offhand_core::config::Config;
use offhand_core::modes::Mode;
use offhand_core::platform::fake::FakePlatform;
use serde_json::{Value, json};

use super::fit::line;
use super::holder::Holder;
use super::protocol::{INTERNAL_ERROR, MESSAGE_BYTES, serve};
use super::test_client::{exchange, modern, refused, request, text};
use crate::test_desktop::{bare, desktop, window};

/// The line a server writes for `asked` on a window whose title is as long
/// as a message, which holds the text of its snapshot past the limit.
fn answered(asked: &Value) -> (usize, Value) {
    let title = "\"t\u{7}".repeat(MESSAGE_BYTES / 3);
    let mut platform = FakePlatform::new();
    platform.set_window(window(105, "canvas", &title), bare(&title));
    let mut config = Config::default();
    config.limits.snapshot_text_chars = 2 * MESSAGE_BYTES;
    let mut holder = Holder::new(Mode::Background, &config).unwrap();
    let mut output = Vec::new();
    let input = format!("{asked}\n");
    let platform = Ok(&mut platform as _);
    serve(&mut input.as_bytes(), &mut output, platform, &mut holder).unwrap();
    (output.len(), serde_json::from_slice(&output).unwrap())
}

fn observe(id: usize, json: bool) -> Value {
    let arguments = json!({ "window": 105, "json": json });
    let params = json!({ "name": "observe", "arguments": arguments });
    modern("a".repeat(id), "tools/call", params)
}

#[test]
fn a_snapshot_longer_than_a_message_is_cut_at_a_line_and_says_so() {
    let (length, reply) = answered(&observe(5, false));
    assert!(length <= MESSAGE_BYTES, "{length}");
    assert_eq!(reply["id"], "aaaaa");
    assert_eq!(reply["result"]["isError"], false);
    let said = text(&reply);
    // The title is on the second line, which is too long, so none of it is.
    assert!(said.starts_with("snapshot 1\n(cut here: "), "{said:.200}");
    assert!(
        said.contains("1048576 bytes; observe a part"),
        "{said:.200}"
    );
    // The line about the picture there was no room for comes after it.
    let after = reply["result"]["content"][1]["text"].as_str().unwrap();
    assert!(after.starts_with("no picture: "), "{after}");
}

#[test]
fn a_snapshot_as_json_that_does_not_fit_is_a_failure_that_says_what_to_do() {
    let (length, reply) = answered(&observe(5, true));
    assert!(length <= MESSAGE_BYTES, "{length}");
    assert_eq!(reply["result"]["isError"], true);
    assert!(text(&reply).starts_with("io: the window as JSON does not fit"));
}

#[test]
fn an_id_that_fills_the_message_gets_an_error_that_fits() {
    let long = |spare: usize| "a".repeat(MESSAGE_BYTES - spare);
    // Room for an error beside the id, and none.
    for (spare, whole) in [(190, true), (60, false)] {
        let asked = json!({ "jsonrpc": "2.0", "id": long(spare), "result": {
            "content": [{ "type": "text", "text": "x".repeat(500) }],
        }});
        let line = line(&asked);
        assert!(line.len() < MESSAGE_BYTES, "{}", line.len());
        let reply: Value = serde_json::from_str(&line).unwrap();
        let said = refused(&reply, INTERNAL_ERROR);
        assert!(said.contains("beside an `id` this long"), "{said}");
        assert_eq!(reply.get("id").is_some(), whole, "{spare}");
    }
}

/// Every length around the limit: what fits is written as it is, and what
/// does not is as long as it can be.
#[test]
fn a_text_keeps_as_much_as_fits() {
    let reply = |chars: usize| {
        let text = "\u{1}\"\u{e9}y".repeat(chars / 4) + &"y".repeat(chars % 4);
        json!({ "jsonrpc": "2.0", "id": 1, "result": {
            "content": [{ "type": "text", "text": text }], "isError": false,
        }})
    };
    let around = reply(0).to_string().len();
    // Each four characters take 6, 2, 2 and 1 bytes.
    let most = (MESSAGE_BYTES - 1 - around) / 11 * 4;
    assert_eq!(line(&reply(most)), reply(most).to_string());
    for more in [4, 5, 40, most] {
        let line = line(&reply(most + more));
        let spare = (MESSAGE_BYTES - 1).checked_sub(line.len());
        assert!(spare.is_some_and(|spare| spare < 6), "{more}: {spare:?}");
        assert!(line.contains("(cut here: "));
    }
}

#[test]
fn a_message_of_exactly_the_size_limit_is_read_with_either_line_break() {
    let ping = request(7, "ping", json!({})).to_string();
    let read = |bytes: usize, end: &str| {
        let mut input = ping.clone().into_bytes();
        input.resize(bytes, b' ');
        input.extend_from_slice(end.as_bytes());
        input.extend_from_slice(ping.as_bytes());
        let mut platform = desktop();
        let config = Config::default();
        exchange(Ok(&mut platform), Mode::Background, &config, &input)
    };
    for end in ["\n", "\r\n"] {
        let out = read(MESSAGE_BYTES, end);
        assert_eq!(out.len(), 2, "{end:?}: {out:?}");
        assert_eq!((&out[0]["id"], &out[1]["id"]), (&json!(7), &json!(7)));
        // One byte more is refused, and the message after it is read.
        for over in [1, 2, 3] {
            let out = read(MESSAGE_BYTES + over, end);
            assert_eq!(out.len(), 2, "{end:?}: {out:?}");
            assert!(refused(&out[0], -32600).contains("1048576 bytes"));
            assert_eq!(out[1]["id"], 7, "{end:?}");
        }
    }
}
