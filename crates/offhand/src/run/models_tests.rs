//! `offhand models` against the stand-in endpoint: what it asks for, what
//! it prints, and what it says when one of its two questions fails.

use std::time::Duration;

use offhand_core::config::{self, HarnessName};
use serde_json::{Value, json};

use super::key::no_store;
use super::models::{Found, ask_with};
use super::own_key_server::{Answer, Server, body, header};
use super::own_key_tests::{KEY, settings, with_key};
use crate::test_desktop::{golden, is_clean};

fn list(names: &[&str]) -> Answer {
    let data: Vec<Value> = names.iter().map(|name| json!({ "id": name })).collect();
    let body = json!({ "object": "list", "data": data }).to_string();
    Answer::with("200 OK", &[], body.as_bytes())
}

/// A reply that is sent piece by piece: that it begins, a thought, and its
/// text in two pieces.
fn pieces() -> Answer {
    let piece = |delta: Value| {
        let piece = json!({ "choices": [{ "index": 0, "delta": delta }] });
        format!("data: {piece}\n\n")
    };
    let text = [
        piece(json!({ "role": "assistant", "content": "" })),
        piece(json!({ "reasoning_content": "hm" })),
        piece(json!({ "content": "rea" })),
        piece(json!({ "content": "dy" })),
        "data: [DONE]\n\n".to_owned(),
    ];
    Answer::with("200 OK", &[], text.concat().as_bytes())
}

fn found(answers: Vec<Answer>) -> (Found, Server) {
    let server = Server::new(answers);
    let found = ask_with(&settings(&server.base()), &with_key, &no_store).expect("an endpoint");
    (found, server)
}

#[test]
fn the_models_are_listed_and_the_first_word_is_timed() {
    let (found, server) = found(vec![list(&["other", "some-model"]), pieces()]);
    assert!(found.good());
    let text = found.to_text();
    let start = format!("2 models at {}\n  other\n  some-model\n", server.base());
    assert!(text.starts_with(&start), "{text}");
    assert!(
        text.contains("\nfirst word of \"some-model\" after "),
        "{text}"
    );
    let data = found.to_json();
    assert_eq!(
        (&data["listed"], &data["streamed"]),
        (&json!(true), &json!(true))
    );
    assert!(data["first_word_ms"].is_u64());

    let requests = server.requests();
    assert_eq!(requests.len(), 2);
    assert!(requests[0].starts_with("GET /v1/models HTTP/1.1\r\n"));
    assert_eq!(body(&requests[0]), "");
    assert!(requests[1].starts_with("POST /v1/chat/completions HTTP/1.1\r\n"));
    let key = Some(format!("Bearer {KEY}"));
    assert!(
        requests
            .iter()
            .all(|one| header(one, "authorization") == key)
    );
    // One short question, the same for everybody.
    let sent: Value = serde_json::from_str(body(&requests[1])).unwrap();
    let said = json!([{ "role": "user", "content": "Reply with the one word: ready" }]);
    assert_eq!(
        sent,
        json!({ "model": "some-model", "messages": said, "stream": true })
    );
}

#[test]
fn the_word_is_timed_when_it_comes_and_not_when_the_reply_ends() {
    // The endpoint sends the first word and keeps the rest.
    let first = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ntransfer-encoding: \
                 chunked\r\n\r\n";
    let piece = "data: {\"choices\":[{\"delta\":{\"content\":\"ready\"}}]}\n\n";
    let chunk = format!("{:x}\r\n{piece}\r\n", piece.len());
    let pause = Duration::from_millis(600);
    let slow = Answer::Late(
        [first, &chunk].concat().into_bytes(),
        pause,
        b"0\r\n\r\n".to_vec(),
    );
    let (found, _server) = found(vec![list(&[]), slow]);
    let data = found.to_json();
    assert_eq!(data["streamed"], true, "{data}");
    let took = data["first_word_ms"].as_u64().unwrap();
    assert!(took < 500, "{took} ms");
}

#[test]
fn a_wrong_name_shows_before_a_run_does() {
    let refused = Answer::with("404 Not Found", &[], b"{}");
    let (found, _server) = found(vec![list(&["other"]), refused]);
    assert!(!found.good());
    let text = found.to_text();
    assert!(text.contains("the model \"some-model\" (harness.model) is not listed\n"));
    assert!(
        text.contains("\"some-model\" gave no word: the endpoint answered 404"),
        "{text}"
    );
    assert_eq!(found.to_json()["listed"], false);
}

#[test]
fn an_endpoint_that_lists_nothing_is_still_timed_and_a_whole_reply_says_so() {
    let none = Answer::with("404 Not Found", &[], b"");
    let (found, _server) = found(vec![none, Answer::completion("ready")]);
    assert!(!found.good());
    let text = found.to_text();
    assert!(
        text.contains(" listed no models: the endpoint answered 404\n"),
        "{text}"
    );
    assert!(
        text.contains("its reply whole and not word by word\n"),
        "{text}"
    );
    let data = found.to_json();
    assert_eq!(
        (&data["listed"], &data["streamed"]),
        (&Value::Null, &json!(false))
    );
    // What is no list is said to be none.
    let (found, _server) = self::found(vec![Answer::completion("x"), pieces()]);
    assert!(found.to_text().contains("with what is no list of models"));
}

#[test]
fn a_name_from_the_endpoint_is_escaped_and_never_the_key() {
    let odd = "a\u{1b}[2J\n\u{202e}b";
    let long = "x".repeat(5000);
    let (found, _server) = found(vec![list(&[odd, KEY, &long]), pieces()]);
    let text = found.to_text();
    assert!(is_clean(&text, 5), "{text}");
    assert!(!text.contains(KEY) && !found.to_json().to_string().contains(KEY));
}

#[test]
fn a_key_that_is_missing_is_said_and_nothing_is_sent() {
    let server = Server::new(Vec::new());
    let found = ask_with(&settings(&server.base()), &|_| None, &no_store).expect("an endpoint");
    assert!(!found.good());
    // The command ends with 1: its JSON is not `ok`, and holds what was
    // found all the same.
    let data = found.to_json();
    let (json, code) = crate::test_desktop::printed_as("models", data.clone(), found.good());
    let json: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(
        (&json["ok"], &json["data"], code),
        (&json!(false), &data, 1)
    );
    let said = "the environment has no variable `OFFHAND_TEST_OWN_KEY`";
    assert_eq!(found.to_text().matches(said).count(), 2);
    assert!(server.requests().is_empty());
}

#[test]
fn a_harness_has_no_list_to_ask_for() {
    let settings = config::Harness {
        name: HarnessName::Claude,
        ..config::Harness::default()
    };
    let none = |name: &str| -> Option<_> { panic!("{name} was read") };
    let Err(error) = ask_with(&settings, &none, &no_store) else {
        panic!("claude is no endpoint");
    };
    assert!(error.message.starts_with("harness.name is `claude`"));
}

#[test]
fn the_json_is_as_the_golden_file_says() {
    let found = Found::sample();
    assert_eq!(
        crate::test_desktop::printed("models", found.to_json()),
        golden("models.json")
    );
}
