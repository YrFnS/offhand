//! What a step cost when it took more than one reply, and what a reply
//! cost that names a count more than once. A step holds the sum of its
//! replies, and none once one of them was not counted: a part of what it
//! cost is not what it cost. The helpers are those of `tokens_tests`.

use offhand_core::brain::{Model, ModelError, Tokens};
use offhand_core::config::{self, HarnessName};
use serde_json::{Value, json};

use super::key::no_store;
use super::own_key::OwnKey;
use super::own_key_server::{Answer, Server};
use super::own_key_tests::{TURN, settings, with_key};
use super::tokens_tests::{CHAT, MESSAGES, SAID, SHAPES, costs_of, piece, reply, run, usage};

/// What a model of the form `name` says to each of `answers`, asked whole
/// or piece by piece as one step asks, and what the step cost by then.
fn step(
    name: HarnessName,
    stream: bool,
    answers: Vec<Answer>,
) -> (Vec<Result<String, ModelError>>, Option<Tokens>) {
    let replies = 0..answers.len();
    let server = Server::new(answers);
    let settings = config::Harness {
        name,
        ..settings(&server.base())
    };
    let mut model = OwnKey::new(&settings, &with_key, &no_store).expect("an endpoint");
    let said = |_| {
        if stream {
            model.reply_in_parts(&TURN, &mut |_| false)
        } else {
            model.reply(&TURN, &mut || false)
        }
    };
    let said = replies.map(said).collect();
    (said, model.tokens())
}

/// `usage` of `name` with these counts.
fn counts(name: HarnessName, input: u64, output: u64) -> Value {
    usage(name, &json!(input), &json!(output))
}

/// An answer that is an error, and names counts as a reply does.
fn broken(name: HarnessName) -> Answer {
    let body = json!({ "usage": counts(name, 70_000, 900) }).to_string();
    Answer::with("500 Broken", &[], body.as_bytes())
}

/// Whether each of `said` but the last was to be asked again, and the last
/// is the reply.
fn asked_again(said: &[Result<String, ModelError>]) -> bool {
    let (last, before) = said.split_last().expect("a reply");
    let again = |said: &Result<String, ModelError>| matches!(said, Err(ModelError::Transient(_)));
    before.iter().all(again) && last.as_deref() == Ok("click #7")
}

#[test]
fn a_step_cost_what_its_replies_cost_together_and_an_error_cost_nothing() {
    for (name, stream) in SHAPES {
        // A reply with no text, an error, and the reply that is read.
        let empty = reply(name, stream, "", Some(&counts(name, 1000, 5)));
        let read = reply(name, stream, "click #7", Some(&counts(name, 1200, 34)));
        let (said, cost) = step(name, stream, vec![empty, broken(name), read]);
        assert!(asked_again(&said), "{name:?}, {stream}: {said:?}");
        let both = Tokens {
            input: 2200,
            output: 39,
        };
        assert_eq!(cost, Some(both), "{name:?}, {stream}");
    }
}

#[test]
fn a_step_with_a_reply_that_was_not_counted_has_no_count() {
    // An answer that breaks off before it is whole.
    let short = b"HTTP/1.1 200 OK\r\ncontent-length: 500\r\n\r\n{\"choices\"";
    for (name, stream) in SHAPES {
        let counted = Some(counts(name, 1200, 34));
        let read = || reply(name, stream, "click #7", counted.as_ref());
        let empty = |usage: Option<&Value>| reply(name, stream, "", usage);
        for (case, answers) in [
            ("first", vec![empty(None), read()]),
            (
                "last",
                vec![
                    empty(counted.as_ref()),
                    reply(name, stream, "click #7", None),
                ],
            ),
            ("broke off", vec![Answer::Says(short.to_vec()), read()]),
        ] {
            let (said, cost) = step(name, stream, answers);
            assert!(asked_again(&said), "{name:?}, {stream}, {case}: {said:?}");
            assert_eq!(cost, None, "{name:?}, {stream}, {case}");
        }
    }
}

#[test]
fn a_count_that_a_reply_names_more_than_once_is_the_last_it_names() {
    let said = json!({ "index": 0, "delta": { "content": "click #7" }, "finish_reason": null });
    let stop = json!({ "index": 0, "delta": {}, "finish_reason": "stop" });
    let chat = piece(&json!({ "choices": [said], "usage": counts(CHAT, 5, 1) }))
        + &piece(&json!({ "choices": [stop], "usage": null }))
        + &piece(&json!({ "choices": [], "usage": counts(CHAT, 1200, 34) }))
        + "data: [DONE]\n\n";
    let start = json!({ "content": [], "usage": { "input_tokens": 25, "output_tokens": 1 } });
    let text = json!({ "type": "text_delta", "text": "click #7" });
    let wrote = |usage: Value| piece(&json!({ "type": "message_delta", "usage": usage }));
    let end = json!({ "delta": { "stop_reason": "end_turn" },
                      "usage": { "input_tokens": 30, "output_tokens": 15 } });
    let message = piece(&json!({ "type": "message_start", "message": start }))
        + &piece(&json!({ "type": "content_block_delta", "delta": text }))
        + &wrote(json!({ "output_tokens": 10 }))
        + &piece(&end);
    for (name, pieces, input, output) in [(CHAT, chat, 1200, 34), (MESSAGES, message, 30, 15)] {
        let answer = Answer::with("200 OK", &[], pieces.as_bytes());
        let cost = Tokens { input, output };
        assert_eq!(costs_of(name, true, vec![answer]), [Some(cost)], "{name:?}");
    }
}

#[test]
fn a_run_logs_no_count_for_a_step_one_of_whose_replies_was_not_counted() {
    let empty = |usage: Option<&Value>| reply(CHAT, false, "", usage);
    let server = Server::new(vec![
        // The first step: a reply that names no count, then one that does.
        // The step after it is counted as any other.
        empty(None),
        reply(CHAT, false, SAID[0], Some(&counts(CHAT, 1200, 34))),
        // The second: each of its two replies names its counts.
        empty(Some(&counts(CHAT, 100, 2))),
        reply(CHAT, false, SAID[1], Some(&counts(CHAT, 1300, 8))),
    ]);
    let ran = run("again", CHAT, "[run]\nretry_millis = 1\n", &server);
    assert_eq!(server.requests().len(), 4);
    assert_eq!(ran.log[1].get("input_tokens"), None, "{:?}", ran.log);
    assert_eq!(ran.log[1].get("output_tokens"), None);
    assert_eq!(ran.log[2]["input_tokens"], 1400, "{:?}", ran.log);
    assert_eq!(ran.log[2]["output_tokens"], 10);
    let end = "tokens, as the model's service counted them, in 1 of 2 steps: 1400 in, 10 out\n\
               done in 2 steps: the message is open\n";
    assert_eq!(ran.outcome.end_text(), end);
    assert_eq!(ran.outcome.to_json()["end"]["counted_steps"], 1);
}
