//! A session behind its requests, with a hand-made session in the place of
//! offhand's.

use std::io::{BufRead as _, Write as _};
use std::sync::Arc;
use std::thread;

use serde_json::{Value, json};

use super::exchange::{Exchange, Input, Output};
use super::request_tests::read;
use super::{Answer, Body};

fn post(exchange: &Exchange, headers: &str, message: &Value) -> Answer {
    let head = read(&format!("POST /mcp HTTP/1.1\r\nHost: a\r\n{headers}\r\n")).unwrap();
    exchange.post(&head, message.to_string().as_bytes())
}

/// The next message the session is given.
fn next(input: &mut Input) -> Value {
    let mut line = String::new();
    input.read_line(&mut line).unwrap();
    serde_json::from_str(&line).unwrap()
}

fn say(output: &mut Output, id: impl Into<Value>, key: &str, value: Value) {
    let reply = json!({ "jsonrpc": "2.0", "id": id.into(), key: value });
    writeln!(output, "{reply}").unwrap();
}

fn message(id: impl Into<Value>, method: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id.into(), "method": method, "params": {} })
}

/// A session with a client that has its name, `one`.
fn begun() -> (Arc<Exchange>, Input, Output) {
    let (exchange, mut input, mut output) = Exchange::new("one".to_owned());
    let asks = Arc::clone(&exchange);
    let opened = thread::spawn(move || post(&asks, "", &message(0, "initialize")));
    assert_eq!(next(&mut input)["method"], "initialize");
    say(&mut output, 0, "result", json!({}));
    let answer = opened.join().unwrap();
    assert_eq!(answer.status, 200);
    let named = ("Mcp-Session-Id", "one".to_owned());
    assert_eq!(answer.headers, [named]);
    (exchange, input, output)
}

/// The session `offhand mcp --desktop both` serves answers a `stop` while a
/// call runs.
#[test]
fn each_request_gets_its_own_answer_in_any_order() {
    let (exchange, mut input, mut output) = begun();
    let ask = |id: Value| {
        let exchange = Arc::clone(&exchange);
        thread::spawn(move || post(&exchange, "Mcp-Session-Id: one\r\n", &message(id, "ping")))
    };
    let first = ask(json!(1));
    assert_eq!(next(&mut input)["id"], 1);
    // Another id than the number.
    let second = ask(json!("1"));
    assert_eq!(next(&mut input)["id"], "1");
    let same = post(&exchange, "Mcp-Session-Id: one\r\n", &message(1, "ping"));
    assert_eq!(same.status, 400);
    say(&mut output, "1", "result", json!("second"));
    say(&mut output, 1, "result", json!("first"));
    for (asked, wanted) in [(first, "first"), (second, "second")] {
        let Body::Json(body) = asked.join().unwrap().body else {
            panic!("no JSON");
        };
        assert!(body.contains(wanted), "{body}");
    }
}

#[test]
fn a_request_names_the_session_it_is_for() {
    let (exchange, ..) = begun();
    let status = |headers: &str, message: &Value| post(&exchange, headers, message).status;
    let told = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
    for message in [&message(1, "tools/list"), &told] {
        assert_eq!(status("", message), 400);
        assert_eq!(status("Mcp-Session-Id: two\r\n", message), 404);
    }
    assert_eq!(status("Mcp-Session-Id: one\r\n", &told), 202);
    let ends = |headers: &str| {
        let head = read(&format!("DELETE /mcp HTTP/1.1\r\nHost: a\r\n{headers}\r\n"));
        exchange
            .ends(&head.unwrap())
            .map_err(|refused| refused.status)
    };
    assert_eq!(ends(""), Err(400));
    assert_eq!(ends("Mcp-Session-Id: two\r\n"), Err(404));
    assert_eq!(ends("Mcp-Session-Id: one\r\n"), Ok(()));
}

#[test]
fn a_second_client_does_not_get_the_name_of_the_session() {
    let (exchange, mut input, mut output) = begun();
    let asks = Arc::clone(&exchange);
    let second = thread::spawn(move || post(&asks, "", &message(0, "initialize")));
    next(&mut input);
    let refused = json!({ "code": -32600, "message": "`initialize` was already answered" });
    say(&mut output, 0, "error", refused);
    let answer = second.join().unwrap();
    assert!(answer.headers.is_empty(), "{answer:?}");
}

#[test]
fn a_session_that_is_over_answers_nobody() {
    let (exchange, mut input, output) = begun();
    let asks = Arc::clone(&exchange);
    let ping = message(1, "ping");
    let waits = thread::spawn(move || post(&asks, "Mcp-Session-Id: one\r\n", &ping));
    next(&mut input);
    exchange.end();
    let mut rest = String::new();
    assert_eq!(input.read_line(&mut rest).unwrap(), 0, "{rest}");
    drop(output);
    assert_eq!(waits.join().unwrap().status, 500);
    let late = post(&exchange, "Mcp-Session-Id: one\r\n", &message(2, "ping"));
    assert_eq!(late.status, 404);
}

#[test]
fn what_is_no_message_does_not_reach_the_session() {
    let (exchange, input, output) = begun();
    // Whatever reaches it would have nobody to answer it.
    drop((input, output));
    let head = read("POST /mcp HTTP/1.1\r\nHost: a\r\nMcp-Session-Id: one\r\n\r\n").unwrap();
    for body in [
        "",
        " \r\n ",
        "{",
        "[]",
        "\"a\"",
        "{\"jsonrpc\":\"2.0\",\"id\":[],\"method\":\"a\"}",
    ] {
        assert_eq!(exchange.post(&head, body.as_bytes()).status, 400, "{body}");
    }
    let old = "Mcp-Session-Id: one\r\nMCP-Protocol-Version: 2024-11-05\r\n";
    assert_eq!(post(&exchange, old, &message(1, "ping")).status, 400);
    let other = "Mcp-Session-Id: one\r\nMcp-Method: tools/list\r\n";
    assert_eq!(post(&exchange, other, &message(1, "ping")).status, 400);
}
