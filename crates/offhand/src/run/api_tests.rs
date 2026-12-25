//! Anthropic's Messages API as the model of a run, against the stand-in
//! endpoint: what a request holds, how a reply is read, and which replies
//! are not taken. No test asks the real service.

use offhand_core::brain::{Model, ModelError};
use offhand_core::config::{self, HarnessName};
use serde_json::{Value, json};

use super::api::Api;
use super::key::no_store;
use super::models::ask_with;
use super::own_key::OwnKey;
use super::own_key_server::{Answer, Server, body, header, header_names};
use super::own_key_tests::{KEY, TURN, settings, with_key};

fn anthropic(base: &str) -> config::Harness {
    config::Harness {
        name: HarnessName::Anthropic,
        reply_tokens: 5000,
        ..settings(base)
    }
}

/// A message that holds `content` and ended for the reason `stop`.
fn message(content: &Value, stop: &Value) -> Answer {
    let body = json!({
        "id": "msg_1", "type": "message", "role": "assistant",
        "content": content, "stop_reason": stop,
    });
    Answer::with("200 OK", &[], body.to_string().as_bytes())
}

fn text(text: &str) -> Value {
    json!([{ "type": "text", "text": text }])
}

fn ask(settings: &config::Harness) -> Result<String, ModelError> {
    let mut model = OwnKey::new(settings, &with_key, &no_store).expect("an endpoint");
    model.reply(&TURN, &mut || false)
}

fn answered(answer: Answer) -> Result<String, ModelError> {
    let server = Server::new(vec![answer]);
    ask(&anthropic(&server.base()))
}

#[test]
fn a_request_holds_the_rules_the_turn_and_the_key_as_that_api_wants_them() {
    let content = json!([
        { "type": "thinking", "thinking": "", "signature": "x" },
        { "type": "text", "text": "\nclick #7\n" },
        { "type": "text", "text": "click #8\n" },
    ]);
    let server = Server::new(vec![message(&content, &json!("end_turn"))]);
    let reply = ask(&anthropic(&server.base()));
    assert_eq!(reply.as_deref(), Ok("click #7\nclick #8"));

    let requests = server.requests();
    let request = &requests[0];
    assert!(
        request.starts_with("POST /v1/messages HTTP/1.1\r\n"),
        "{request}"
    );
    let names = [
        "accept",
        "anthropic-version",
        "content-length",
        "content-type",
        "host",
        "user-agent",
        "x-api-key",
    ];
    assert_eq!(header_names(request), names);
    assert_eq!(header(request, "x-api-key").as_deref(), Some(KEY));
    let version = header(request, "anthropic-version");
    assert_eq!(version.as_deref(), Some("2026-10-21"));
    assert_eq!(request.matches(KEY).count(), 1);
    let sent: Value = serde_json::from_str(body(request)).expect("a JSON body");
    let wanted = json!({
        "model": "some-model",
        "max_tokens": 5000,
        "system": TURN.instructions,
        "messages": [{ "role": "user", "content": TURN.message() }],
        "stream": false,
    });
    assert_eq!(sent, wanted);
}

#[test]
fn a_reply_that_is_not_whole_is_not_taken() {
    // `click #12`, cut in the middle, is a line of its own.
    let fails = |stop: &Value| match answered(message(&text("click #1"), stop)) {
        Err(ModelError::Final(why)) => why,
        other => panic!("{other:?}"),
    };
    let cut = fails(&json!("max_tokens"));
    assert!(
        cut.contains("5000 tokens harness.reply_tokens allows"),
        "{cut}"
    );
    assert!(fails(&json!("refusal")).contains("refused"));
    for stop in [
        json!("model_context_window_exceeded"),
        json!("tool_use"),
        json!("a reason of next year"),
        Value::Null,
    ] {
        assert!(fails(&stop).contains("taken"), "{stop}");
    }
    let whole = answered(message(&text("click #1"), &json!("end_turn")));
    assert_eq!(whole.as_deref(), Ok("click #1"));
}

#[test]
fn what_is_no_message_is_no_reply() {
    let empty = answered(message(&json!([]), &json!("end_turn")));
    assert!(matches!(empty, Err(ModelError::Transient(_))), "{empty:?}");
    let Err(ModelError::Final(why)) = answered(Answer::completion("click #7")) else {
        panic!("a final error");
    };
    assert!(why.contains("with what is no message"), "{why}");
    // Its own status for a service that is busy.
    let busy = answered(Answer::with("529 Overloaded", &[], b"{}"));
    assert!(matches!(busy, Err(ModelError::Transient(_))), "{busy:?}");
    // The key is in no error, also where the service says it back.
    let echo = json!({ "error": { "message": format!("bad key {KEY}") } }).to_string();
    let refused = answered(Answer::with("401 Unauthorized", &[], echo.as_bytes()));
    let Err(ModelError::Final(why)) = refused else {
        panic!("a final error");
    };
    assert!(
        why.contains("answered 401") && !why.contains("bad key"),
        "{why}"
    );
}

#[test]
fn the_least_thinking_is_asked_for_where_that_api_has_it() {
    let refused = || Answer::with("400 Bad Request", &[], b"{}");
    let done = || message(&text("click #7"), &json!("end_turn"));
    let server = Server::new(vec![refused(), done(), done()]);
    let settings = config::Harness {
        efforts: vec!["minimal".to_owned(), "low".to_owned()],
        ..anthropic(&server.base())
    };
    let mut model = OwnKey::new(&settings, &with_key, &no_store).expect("an endpoint");
    for _ in 0..2 {
        assert!(model.reply(&TURN, &mut || false).is_ok());
    }
    let words = server.requests().into_iter().map(|request| {
        let sent: Value = serde_json::from_str(body(&request)).unwrap();
        sent["output_config"].clone()
    });
    let words: Vec<Value> = words.collect();
    let word = |word: &str| json!({ "effort": word });
    assert_eq!(words, [word("minimal"), word("low"), word("low")]);
}

#[test]
fn its_models_are_listed_and_its_first_word_is_timed() {
    let list = json!({ "data": [{ "type": "model", "id": "some-model" }], "has_more": false });
    let stream = "event: message_start\ndata: {\"type\":\"message_start\",\"message\":{}}\n\n\
                  event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\
                  \"delta\":{\"type\":\"text_delta\",\"text\":\"ready\"}}\n\n";
    let server = Server::new(vec![
        Answer::with("200 OK", &[], list.to_string().as_bytes()),
        Answer::with("200 OK", &[], stream.as_bytes()),
    ]);
    let found = ask_with(&anthropic(&server.base()), &with_key, &no_store).expect("an endpoint");
    let data = found.to_json();
    assert!(found.good(), "{data}");
    assert_eq!(
        (&data["listed"], &data["streamed"]),
        (&json!(true), &json!(true))
    );
    let requests = server.requests();
    assert!(requests[0].starts_with("GET /v1/models?limit=1000 HTTP/1.1\r\n"));
    assert_eq!(header(&requests[0], "x-api-key").as_deref(), Some(KEY));
}

#[test]
fn with_no_address_it_is_the_services_own_and_over_https() {
    let api = Api::of(HarnessName::Anthropic, 1).expect("an endpoint");
    assert_eq!(api.base(""), "https://api.anthropic.com/v1");
    assert_eq!(api.base("http://127.0.0.1:9/v1/"), "http://127.0.0.1:9/v1");
}

/// Half of a line can be a line of its own: `click #1` of `click #12`.
#[test]
fn a_reply_that_was_cut_off_is_not_taken_when_it_comes_in_one_piece() {
    let reply = |stop: serde_json::Value| {
        let body = serde_json::json!({
            "choices": [{ "message": { "content": "click #1" }, "finish_reason": stop }],
        });
        Api::Chat.reply(200, body.to_string().as_bytes(), false)
    };
    for stop in ["length", "content_filter"] {
        assert!(
            matches!(reply(stop.into()), Err(ModelError::Final(_))),
            "{stop}"
        );
    }
    assert!(matches!(
        reply("tool_calls".into()),
        Err(ModelError::Transient(_))
    ));
    for whole in ["stop".into(), serde_json::Value::Null] {
        assert_eq!(reply(whole).as_deref(), Ok("click #1"));
    }
}
