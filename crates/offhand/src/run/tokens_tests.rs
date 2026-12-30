//! What a reply cost in tokens is read where its endpoint names it, in each
//! form of API, whole and piece by piece. A reply that names no count, or
//! one that is none, has none, and is read all the same. A run writes each
//! step's counts in its timing log, as numbers alone, and says their sum at
//! its end. The endpoint is the stand-in of `own_key_server`.

use std::ffi::OsString;
use std::fs;

use offhand_core::brain::{Model, Scripted, Tokens};
use offhand_core::config::{self, Config, HarnessName};
use offhand_core::platform::Platform;
use serde_json::{Value, json};

use super::config_tests::Temporary;
use super::key::no_store;
use super::own_key::OwnKey;
use super::own_key_server::{Answer, Server};
use super::own_key_tests::{KEY, KEY_ENV, TURN, settings, with_key};
use super::{Outcome, json_lines, run_keyed};
use crate::args::{Cli, parse};
use crate::step_log::read;
use crate::test_desktop::desktop;

/// What nothing a run gives out may hold: it is in each reply, and no count.
const KEPT_OUT: &str = "KEPT-OUT";

pub(super) const CHAT: HarnessName = HarnessName::OpenaiCompatible;
pub(super) const MESSAGES: HarnessName = HarnessName::Anthropic;

/// Each form of API, with whether its reply comes piece by piece.
pub(super) const SHAPES: [(HarnessName, bool); 4] = [
    (CHAT, false),
    (CHAT, true),
    (MESSAGES, false),
    (MESSAGES, true),
];

/// `input` and `output` as the `usage` of a reply of `name` names them,
/// beside what it names that offhand does not read.
pub(super) fn usage(name: HarnessName, input: &Value, output: &Value) -> Value {
    if name == CHAT {
        let details = json!({ "cached_tokens": 7, "note": KEPT_OUT });
        json!({ "prompt_tokens": input, "completion_tokens": output, "total_tokens": 9,
                "prompt_tokens_details": details })
    } else {
        json!({ "input_tokens": input, "output_tokens": output, "service_tier": KEPT_OUT })
    }
}

/// `data` as an event of a reply that comes piece by piece.
pub(super) fn piece(data: &Value) -> String {
    format!("data: {data}\n\n")
}

/// A reply of `name` that says `said`, whole or as a `stream` of pieces,
/// with `usage` where such a reply names it. A message that comes in pieces
/// names what it was sent as it starts, with a first count of what it wrote,
/// and what it wrote in the end as it ends.
pub(super) fn reply(name: HarnessName, stream: bool, said: &str, usage: Option<&Value>) -> Answer {
    let with = |mut data: Value, usage: Option<&Value>| {
        if let Some(usage) = usage {
            data["usage"] = usage.clone();
        }
        data
    };
    let body = match (name == CHAT, stream) {
        (true, false) => {
            let message = json!({ "role": "assistant", "content": said });
            let choice = json!({ "index": 0, "message": message, "finish_reason": "stop" });
            with(json!({ "id": KEPT_OUT, "choices": [choice] }), usage).to_string()
        }
        (true, true) => {
            let one = |delta: Value, stop: Value| {
                let choice = json!({ "index": 0, "delta": delta, "finish_reason": stop });
                piece(&json!({ "id": KEPT_OUT, "choices": [choice], "usage": null }))
            };
            let counted = usage.map(|usage| piece(&json!({ "choices": [], "usage": usage })));
            one(json!({ "content": said }), Value::Null)
                + &one(json!({}), json!("stop"))
                + &counted.unwrap_or_default()
                + "data: [DONE]\n\n"
        }
        (false, false) => {
            let content = json!([{ "type": "text", "text": said }]);
            let message = json!({ "id": KEPT_OUT, "content": content, "stop_reason": "end_turn" });
            with(message, usage).to_string()
        }
        (false, true) => {
            let wrote = usage.and_then(|usage| usage.get("output_tokens"));
            let mut sent = usage.cloned();
            if let Some(first) = sent.as_mut().and_then(|sent| sent.get_mut("output_tokens")) {
                *first = 1.into();
            }
            let start = with(json!({ "id": KEPT_OUT, "content": [] }), sent.as_ref());
            let text = json!({ "type": "text_delta", "text": said });
            let end = json!({ "delta": { "stop_reason": "end_turn" } });
            let end = match (wrote, usage) {
                (Some(wrote), _) => with(end, Some(&json!({ "output_tokens": wrote }))),
                // What is no object is the same in both places.
                (None, usage) => with(end, usage.filter(|usage| !usage.is_object())),
            };
            piece(&json!({ "type": "message_start", "message": start }))
                + &piece(&json!({ "type": "content_block_delta", "delta": text }))
                + &piece(&end)
        }
    };
    Answer::with("200 OK", &[], body.as_bytes())
}

/// What each reply cost that a stand-in of `name` gives with each of
/// `usages`, asked whole or piece by piece.
fn costs(name: HarnessName, stream: bool, usages: &[Option<Value>]) -> Vec<Option<Tokens>> {
    let answers = usages.iter();
    let answers = answers.map(|usage| reply(name, stream, "click #7", usage.as_ref()));
    costs_of(name, stream, answers.collect())
}

/// The same of `answers`, each of which says `click #7` and is read as a
/// reply, whatever else it holds.
pub(super) fn costs_of(
    name: HarnessName,
    stream: bool,
    answers: Vec<Answer>,
) -> Vec<Option<Tokens>> {
    let replies = 0..answers.len();
    let server = Server::new(answers);
    let settings = config::Harness {
        name,
        ..settings(&server.base())
    };
    let mut model = OwnKey::new(&settings, &with_key, &no_store).expect("an endpoint");
    let cost = |_| {
        let said = if stream {
            model.reply_in_parts(&TURN, &mut |_| false)
        } else {
            model.reply(&TURN, &mut || false)
        };
        assert_eq!(said.as_deref(), Ok("click #7"), "{name:?}, {stream}");
        let cost = model.tokens();
        assert_eq!(model.tokens(), None, "a cost is told once");
        cost
    };
    replies.map(cost).collect()
}

#[test]
fn each_form_of_api_names_what_a_reply_cost_whole_and_piece_by_piece() {
    for (name, stream) in SHAPES {
        let named = usage(name, &json!(1200), &json!(34));
        let cost = Tokens {
            input: 1200,
            output: 34,
        };
        // The second reply's cost is its own, and not the two together.
        let all = costs(name, stream, &[Some(named.clone()), Some(named)]);
        assert_eq!(all, [Some(cost), Some(cost)], "{name:?}, {stream}");
    }
}

#[test]
fn a_message_was_sent_what_its_service_read_from_its_cache_too() {
    for stream in [false, true] {
        let cached = json!({ "input_tokens": 25, "cache_creation_input_tokens": 100,
                             "cache_read_input_tokens": 2000, "output_tokens": 15,
                             "cache_creation": { "ephemeral_5m_input_tokens": 100 } });
        let none = json!({ "input_tokens": 25, "cache_creation_input_tokens": null,
                           "cache_read_input_tokens": null, "output_tokens": 15 });
        let unreadable = json!({ "input_tokens": 25, "cache_read_input_tokens": "2000",
                                 "output_tokens": 15 });
        let cost = |input| Some(Tokens { input, output: 15 });
        let all = costs(MESSAGES, stream, &[cached, none, unreadable].map(Some));
        assert_eq!(all, [cost(2125), cost(25), None], "{stream}");
    }
}

#[test]
fn a_reply_that_names_no_counts_has_none() {
    for (name, stream) in SHAPES {
        let all = costs(name, stream, &[None, Some(json!({})), Some(Value::Null)]);
        assert_eq!(all, [None, None, None], "{name:?}, {stream}");
    }
    // A message that names no count as it ends wrote more than the one token
    // its start names.
    let start = json!({ "usage": { "input_tokens": 25, "output_tokens": 1 } });
    let text = json!({ "type": "text_delta", "text": "click #7" });
    let pieces = piece(&json!({ "type": "message_start", "message": start }))
        + &piece(&json!({ "type": "content_block_delta", "delta": text }))
        + &piece(&json!({ "delta": { "stop_reason": "end_turn" } }));
    let started = Answer::with("200 OK", &[], pieces.as_bytes());
    assert_eq!(costs_of(MESSAGES, true, vec![started]), [None]);
}

/// What an endpoint may write where a count belongs, and what tries to end
/// a line of the log and start one of its own.
fn no_counts() -> Vec<Value> {
    let breaks = "12\n{\"record\":\"end\",\"run\":\"1-1\",\"state\":\"done\"}";
    vec![
        json!("1200"),
        json!(breaks),
        json!(-1),
        json!(12.5),
        json!(u64::from(u32::MAX) + 1),
        json!(u64::MAX),
        json!(1e300),
        json!([1200]),
        json!({ "tokens": 1200 }),
        json!(true),
        Value::Null,
    ]
}

#[test]
fn what_is_no_count_is_none_and_the_reply_is_read_all_the_same() {
    for (name, stream) in SHAPES {
        let good = json!(34);
        let mut usages = Vec::new();
        for bad in no_counts() {
            usages.push(Some(usage(name, &bad, &good)));
            usages.push(Some(usage(name, &good, &bad)));
            // In the place of all the counts.
            usages.push(Some(bad));
        }
        let all = costs(name, stream, &usages);
        assert!(
            all.iter().all(Option::is_none),
            "{name:?}, {stream}: {all:?}"
        );
    }
}

/// What one run gave out: its outcome and the lines of its timing log.
pub(super) struct Ran {
    pub outcome: Outcome,
    pub log: Vec<Value>,
    /// Everything it printed or wrote, as one text.
    all: String,
}

/// Runs a task in background mode with the stand-in `server` as its model,
/// of the form `name`, the timing log on and `more` in the config. `test`
/// keeps the files of two tests apart.
pub(super) fn run(test: &str, name: HarnessName, more: &str, server: &Server) -> Ran {
    let log = format!("offhand-run-tokens-{}-{test}.jsonl", std::process::id());
    let config = format!(
        "[harness]\nname = \"{}\"\nmodel = \"some-model\"\nbase_url = \"{}\"\n\
         key_env = \"{KEY_ENV}\"\n{more}[timing]\nlog = true\nfile = '{log}'\n",
        name.word(),
        server.base()
    );
    let config = Temporary::new(&format!("tokens-{test}.toml"), &config);
    let log = std::env::temp_dir().join(log);
    _ = fs::remove_file(&log);
    let line = ["run", "open Ana's message", "--mode", "background"];
    let line = line.into_iter().chain(["--app", "mail", "--config"]);
    let line = line.map(str::to_owned).chain([config.path()]);
    let Ok(Cli::Run(args)) = parse(line) else {
        panic!("the arguments of run parse");
    };
    let scripted = |_: &str| -> Scripted { panic!("no script is read") };
    let key = |name: &str| (name == KEY_ENV).then(|| OsString::from(KEY));
    let (mut platform, mut printed) = (desktop(), Vec::new());
    let outcome = run_keyed(
        &args,
        Some(&mut printed),
        scripted,
        None,
        &key,
        |_: &Config, _| Ok(&mut platform as &mut dyn Platform),
    )
    .expect("the run starts");
    let written = fs::read_to_string(&log).expect("the log was written");
    _ = fs::remove_file(&log);
    // Every line is a record as `offhand replay` takes one: numbers, and
    // words of its fixed lists.
    for line in written.lines() {
        read::parse(line).unwrap_or_else(|why| panic!("{why}: {line}"));
    }
    let json = outcome.to_json().to_string();
    let lines = json_lines::end(&outcome).to_string();
    let printed = String::from_utf8(printed).expect("the run prints text");
    let all = [printed, outcome.to_text(), json, lines, written.clone()].join("\n");
    assert!(!all.contains(KEY) && !all.contains(KEPT_OUT), "{all}");
    let record = |line: &str| serde_json::from_str(line).expect("a line of JSON");
    Ran {
        outcome,
        log: written.lines().map(record).collect(),
        all,
    }
}

/// The two replies of a run that is done at its second step.
pub(super) const SAID: [&str; 2] = ["click #7", "done \"the message is open\""];

#[test]
fn a_run_logs_what_each_step_cost_and_says_the_sum_at_its_end() {
    let first = usage(CHAT, &json!(1200), &json!(34));
    let second = usage(CHAT, &json!(1300), &json!(8));
    let server = Server::new(vec![
        reply(CHAT, false, SAID[0], Some(&first)),
        reply(CHAT, false, SAID[1], Some(&second)),
    ]);
    let ran = run("sum", CHAT, "", &server);
    // The log: a start, the two steps, each with its own counts, and an end.
    let counts = |record: &Value| {
        (
            record["input_tokens"].clone(),
            record["output_tokens"].clone(),
        )
    };
    let counts: Vec<_> = ran.log.iter().map(counts).collect();
    let none = (Value::Null, Value::Null);
    let logged = [
        none.clone(),
        (json!(1200), json!(34)),
        (json!(1300), json!(8)),
        none,
    ];
    assert_eq!(counts, logged, "{:?}", ran.log);
    // The end, in each form the run prints it: how it ended stays the last
    // line, where a program that starts a run reads it.
    let end = "tokens, as the model's service counted them: 2500 in, 42 out\n\
               done in 2 steps: the message is open\n";
    assert_eq!(ran.outcome.end_text(), end);
    assert!(ran.outcome.to_text().ends_with(end));
    let data = ran.outcome.to_json();
    let sum = json!({ "state": "done", "message": "done in 2 steps: the message is open",
                      "input_tokens": 2500, "output_tokens": 42, "counted_steps": 2 });
    assert_eq!(data["end"], sum);
    let mut line = sum;
    line["event"] = "end".into();
    line["steps"] = 2.into();
    assert_eq!(json_lines::end(&ran.outcome), line);
}

#[test]
fn a_step_that_was_not_counted_has_no_count_and_the_sum_says_so() {
    let counted = usage(MESSAGES, &json!(25), &json!(15));
    let server = Server::new(vec![
        reply(MESSAGES, true, SAID[0], Some(&counted)),
        reply(MESSAGES, true, SAID[1], None),
    ]);
    // Asked piece by piece, as a run asks whose lines run as they arrive.
    let ran = run(
        "part",
        MESSAGES,
        "[run]\nlines_as_they_arrive = true\n",
        &server,
    );
    assert_eq!(ran.log[1]["input_tokens"], 25, "{:?}", ran.log);
    assert_eq!(ran.log[1]["output_tokens"], 15);
    assert_eq!(ran.log[2].get("input_tokens"), None, "{:?}", ran.log);
    assert_eq!(ran.log[2].get("output_tokens"), None);
    let end = "tokens, as the model's service counted them, in 1 of 2 steps: 25 in, 15 out\n\
               done in 2 steps: the message is open\n";
    assert_eq!(ran.outcome.end_text(), end);
    assert_eq!(ran.outcome.to_json()["end"]["counted_steps"], 1);
}

#[test]
fn a_run_that_was_told_no_count_logs_none_and_says_nothing_of_tokens() {
    let breaks = &no_counts()[1];
    for (test, usage) in [
        ("none", None),
        ("hostile", Some(usage(CHAT, breaks, &json!(-5)))),
    ] {
        let answers = SAID.map(|said| reply(CHAT, false, said, usage.as_ref()));
        let ran = run(test, CHAT, "", &Server::new(answers.into()));
        // A start, two steps and an end, and no line more.
        assert_eq!(ran.log.len(), 4, "{:?}", ran.log);
        assert!(!ran.all.contains("tokens"), "{}", ran.all);
        let end = ran.outcome.to_json()["end"].take();
        let said = json!({ "state": "done", "message": "done in 2 steps: the message is open" });
        assert_eq!(end, said);
        assert_eq!(ran.outcome.end_text().lines().count(), 1);
    }
}
