//! A reply that the endpoint sends piece by piece: which texts are handed over
//! and when, which end makes it a reply, and that a run acts on a line before
//! the next one is written. The endpoint is the stand-in of `own_key_server`.

use std::time::{Duration, Instant};

use offhand_core::brain::{Model, ModelError};
use offhand_core::config::{self, HarnessName};
use offhand_core::platform::Platform;
use serde_json::{Value, json};

use super::api::Api;
use super::config_tests::Temporary;
use super::key::no_store;
use super::own_key::OwnKey;
use super::own_key_server::{Answer, Server, body};
use super::own_key_tests::{TURN, settings, with_key};
use super::run_on;
use crate::args::{Cli, parse};
use crate::test_desktop::desktop;

const HEAD: &str =
    "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n";

/// The events of a chat completion that says `texts` and ends with `stop`.
fn chat(texts: &[&str], stop: &Value) -> String {
    let one = |delta: Value, stop: &Value| {
        let choice = json!({ "index": 0, "delta": delta, "finish_reason": stop });
        format!("data: {}\n\n", json!({ "choices": [choice] }))
    };
    let first = one(json!({ "role": "assistant", "content": "" }), &Value::Null);
    let texts = texts
        .iter()
        .map(|text| one(json!({ "content": text }), &Value::Null));
    first + &texts.collect::<String>() + &one(json!({}), stop) + "data: [DONE]\n\n"
}

/// The same of one of Anthropic's messages, which thinks first.
fn message(texts: &[&str], stop: &str) -> String {
    let event = |kind: &str, data: Value| {
        let mut data = data;
        data["type"] = kind.into();
        format!("event: {kind}\ndata: {data}\n\n")
    };
    let delta = |delta: Value| event("content_block_delta", json!({ "index": 0, "delta": delta }));
    let texts = texts
        .iter()
        .map(|text| delta(json!({ "type": "text_delta", "text": text })));
    event(
        "message_start",
        json!({ "message": { "content": [], "stop_reason": null } }),
    ) + &event("ping", json!({}))
        + &delta(json!({ "type": "thinking_delta", "thinking": "click #9\n" }))
        + &texts.collect::<String>()
        + &event("message_delta", json!({ "delta": { "stop_reason": stop } }))
        + &event("message_stop", json!({}))
}

fn model(server: &Server, name: HarnessName) -> OwnKey {
    let settings = config::Harness {
        name,
        ..settings(&server.base())
    };
    OwnKey::new(&settings, &with_key, &no_store).expect("an endpoint")
}

/// The reply to one turn, and every text that was handed over before it.
fn ask(name: HarnessName, answer: Answer) -> (Result<String, ModelError>, Vec<String>) {
    let server = Server::new(vec![answer]);
    let mut texts = Vec::new();
    let reply = model(&server, name).reply_in_parts(&TURN, &mut |text| {
        texts.extend(text.map(str::to_owned));
        false
    });
    let sent: Value = serde_json::from_str(body(&server.requests()[0])).expect("a JSON body");
    assert_eq!(sent["stream"], true);
    (reply, texts)
}

fn says(events: &str) -> Answer {
    Answer::Says(format!("{HEAD}{events}").into_bytes())
}

#[test]
fn the_texts_of_a_reply_come_in_order_and_are_the_reply() {
    let texts = ["cli", "ck #1", "2\nwait 5"];
    for (name, events) in [
        (HarnessName::OpenaiCompatible, chat(&texts, &json!("stop"))),
        (HarnessName::Anthropic, message(&texts, "end_turn")),
    ] {
        let (reply, given) = ask(name, says(&events));
        assert_eq!(reply.as_deref(), Ok("click #12\nwait 5"));
        assert_eq!(given, texts);
    }
}

#[test]
fn a_reply_that_did_not_end_as_a_whole_one_is_none() {
    let texts = ["click #1"];
    for (events, ends_the_run) in [
        (chat(&texts, &json!("length")), true),
        (chat(&texts, &json!("content_filter")), true),
        (chat(&texts, &Value::Null), false),
    ] {
        let (reply, given) = ask(HarnessName::OpenaiCompatible, says(&events));
        let error = reply.expect_err(&events);
        assert_eq!(matches!(error, ModelError::Final(_)), ends_the_run);
        assert_eq!(given, texts);
    }
    let (reply, _) = ask(HarnessName::Anthropic, says(&message(&texts, "max_tokens")));
    assert!(matches!(reply, Err(ModelError::Final(why)) if why.contains("reply_tokens")));
    // The service broke in the middle, or the connection did. Nothing it wrote
    // of that is shown.
    let broke = "data: {\"error\":{\"message\":\"SECRET\"}}\n\n";
    let start = chat(&texts, &Value::Null).replace("data: [DONE]\n\n", "");
    let (reply, _) = ask(HarnessName::OpenaiCompatible, says(&(start + broke)));
    let Err(ModelError::Transient(why)) = reply else {
        panic!("{reply:?}");
    };
    assert!(!why.contains("SECRET"), "{why}");
    let short = "HTTP/1.1 200 OK\r\ncontent-length: 900\r\n\r\n";
    let short = format!("{short}{}", chat(&texts, &json!("stop")));
    let (reply, given) = ask(
        HarnessName::OpenaiCompatible,
        Answer::Says(short.into_bytes()),
    );
    assert!(matches!(reply, Err(ModelError::Transient(_))), "{reply:?}");
    assert_eq!(given, texts);
}

#[test]
fn an_endpoint_that_sends_its_reply_whole_all_the_same_is_read_as_ever() {
    let (reply, given) = ask(
        HarnessName::OpenaiCompatible,
        Answer::completion("click #7"),
    );
    assert_eq!(reply.as_deref(), Ok("click #7"));
    assert!(given.is_empty());
    // An error is no reply, though its body looks like one.
    let error = Answer::with(
        "400 Bad",
        &[],
        chat(&["click #7\n"], &json!("stop")).as_bytes(),
    );
    let (reply, given) = ask(HarnessName::OpenaiCompatible, error);
    assert!(matches!(reply, Err(ModelError::Final(_))), "{reply:?}");
    assert!(given.is_empty());
    assert_eq!(Api::Chat.joined(b"{\"a\":1}\n"), None);
}

#[test]
fn a_text_is_handed_over_while_the_next_one_is_still_written() {
    let events = chat(&["click #1\n", "click #2\n"], &json!("stop"));
    let at = events.find("click #2").expect("the second text");
    let at = events[..at].rfind("data: ").expect("its event");
    let pause = Duration::from_millis(600);
    let answer = || {
        let (first, rest) = events.split_at(at);
        let first = format!("{HEAD}{first}").into_bytes();
        Server::new(vec![Answer::Late(first, pause, rest.into())])
    };
    let server = answer();
    let (begun, mut first) = (Instant::now(), None);
    let reply = model(&server, HarnessName::OpenaiCompatible).reply_in_parts(&TURN, &mut |text| {
        if text.is_some() && first.is_none() {
            first = Some(begun.elapsed());
        }
        false
    });
    assert!(reply.is_ok(), "{reply:?}");
    let (first, whole) = (first.expect("a text"), begun.elapsed());
    println!("first text after {first:?}, the whole reply after {whole:?}");
    assert!(first < pause && whole >= pause, "{first:?} {whole:?}");

    // What the caller does with a text takes no time from the reply, and a yes
    // of the caller's gives the rest up.
    let server = answer();
    let hasty = config::Harness {
        reply_millis: 900,
        ..settings(&server.base())
    };
    let mut hasty = OwnKey::new(&hasty, &with_key, &no_store).expect("an endpoint");
    let reply = hasty.reply_in_parts(&TURN, &mut |text| {
        if text.is_some() {
            std::thread::sleep(Duration::from_millis(700));
        }
        false
    });
    assert!(reply.is_ok(), "{reply:?}");
    let begun = Instant::now();
    let server = answer();
    let mut model = model(&server, HarnessName::OpenaiCompatible);
    let given_up = model.reply_in_parts(&TURN, &mut |text| text.is_some());
    assert!(matches!(given_up, Err(ModelError::Final(_))));
    assert!(begun.elapsed() < pause);
}

/// How long a run takes whose one reply with lines is `wait 1000`, and 1000 ms
/// later `wait 10`, and whose next reply ends it.
fn run_for(arrive: bool) -> Duration {
    let events = chat(&["wait 1000\n", "wait 10"], &json!("stop"));
    let at = events.rfind("wait 10").expect("the second text");
    let at = events[..at].rfind("data: ").expect("its event");
    let first = format!("{HEAD}{}", &events[..at]).into_bytes();
    let late = Answer::Late(first, Duration::from_millis(1_000), events[at..].into());
    let over = says(&chat(&["fail \"enough\""], &json!("stop")));
    let server = Server::new(vec![late, over]);
    let config = format!(
        "[harness]\nname = \"openai-compatible\"\nmodel = \"some-model\"\nbase_url = \"{}\"\n\
         efforts = []\n[run]\nlines_as_they_arrive = {arrive}\n",
        server.base()
    );
    let config = Temporary::new(&format!("parts-{arrive}.toml"), &config);
    let line = ["run", "wait twice", "--mode", "background", "--app", "mail"];
    let line = line.map(str::to_owned).into_iter();
    let line = line.chain(["--config".to_owned(), config.path()]);
    let Ok(Cli::Run(args)) = parse(line) else {
        panic!("the arguments of run parse");
    };
    let mut platform = desktop();
    let begun = Instant::now();
    let ran = run_on(&args, |_, _| Ok(&mut platform as &mut dyn Platform));
    let took = begun.elapsed();
    let data = ran.expect("the run starts").to_json();
    assert_eq!(data["steps"][0]["done"], 2, "{data}");
    assert_eq!(data["steps"][0]["said"], "wait 1000\nwait 10");
    let asked: Value = serde_json::from_str(body(&server.requests()[0])).expect("JSON");
    assert_eq!(asked["stream"], arrive);
    took
}

#[test]
fn a_step_is_shorter_when_its_lines_run_while_the_reply_is_written() {
    let (whole, arriving) = (run_for(false), run_for(true));
    println!("read whole: {whole:?}, as it arrives: {arriving:?}");
    // The second of the first line passes while the second line is written.
    // A busy Mac ate 220 ms of the difference once, so it is a long one.
    assert!(whole >= Duration::from_millis(2_000), "{whole:?}");
    assert!(
        arriving + Duration::from_millis(200) < whole,
        "{arriving:?}"
    );
}
