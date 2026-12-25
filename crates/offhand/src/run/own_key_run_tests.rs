//! A whole run whose model is an endpoint the config file names: it ends
//! as a run with any model does, the stop key ends it while an answer is
//! held, and the key is in nothing the run prints or writes. The endpoint
//! is the stand-in of `own_key_server`.

use std::ffi::OsString;
use std::fs;
use std::time::{Duration, Instant};

use offhand_core::brain::{ModelError, Scripted};
use offhand_core::config::Config;
use offhand_core::platform::fake::{FakePlatform, Received};
use offhand_core::platform::{ElementAction, ElementHandle, Platform};
use serde_json::Value;

use super::config_tests::Temporary;
use super::own_key_server::{Answer, Server, body};
use super::own_key_tests::{KEY, KEY_ENV, answered};
use super::{Outcome, run_keyed};
use crate::args::{Cli, parse};
use crate::test_desktop::desktop;

/// Everything one run gave out: the text it printed as it went, its
/// outcome, and the lines of its timing log.
struct Ran {
    streamed: String,
    outcome: Outcome,
    log: String,
}

impl Ran {
    /// Every output of the run as one text: what it printed step by step,
    /// its text and its JSON at the end, and its timing log.
    fn every_output(&self) -> String {
        let outcome = &self.outcome;
        [
            self.streamed.clone(),
            outcome.to_text(),
            outcome.end_text(),
            outcome.to_json().to_string(),
            self.log.clone(),
        ]
        .join("\n")
    }
}

/// Runs a task in background mode on `platform`, with the stand-in
/// `server` as its model and the timing log on. `name` keeps the files of
/// two tests apart.
fn run(name: &str, server: &Server, platform: &mut FakePlatform) -> Ran {
    let log = format!("offhand-run-own-key-{}-{name}.jsonl", std::process::id());
    let config = format!(
        "[harness]\nname = \"openai-compatible\"\nmodel = \"some-model\"\n\
         base_url = \"{}\"\nkey_env = \"{KEY_ENV}\"\n[run]\nretry_millis = 1\n[timing]\nlog = true\nfile = '{log}'\n",
        server.base()
    );
    let config = Temporary::new(&format!("own-key-{name}.toml"), &config);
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
    let mut streamed = Vec::new();
    let outcome = run_keyed(
        &args,
        Some(&mut streamed),
        scripted,
        None,
        &key,
        |_: &Config, _| Ok(platform as &mut dyn Platform),
    );
    let ran = Ran {
        streamed: String::from_utf8(streamed).expect("the run prints text"),
        outcome: outcome.expect("the run starts"),
        log: fs::read_to_string(&log).expect("the log was written"),
    };
    _ = fs::remove_file(&log);
    ran
}

#[test]
fn a_run_asks_the_endpoint_for_each_reply_and_ends_done() {
    let replies = [
        "Opening it.\n```\nclick #7\n```",
        "done \"the message is open\"",
    ];
    let server = Server::new(replies.map(Answer::completion).into());
    let mut platform = desktop();
    let ran = run("done", &server, &mut platform);

    let data = ran.outcome.to_json();
    assert_eq!(data["end"]["state"], "done", "{data}");
    assert!(ran.outcome.done());
    assert_eq!(data["steps"].as_array().map(Vec::len), Some(2));
    // The reply's line went through the session, as a script's does.
    let pressed = Received::Action(ElementHandle(7), ElementAction::Press);
    assert_eq!(platform.received(), [pressed]);
    // Each turn was one request, and the second showed what became of the
    // first reply.
    let requests = server.requests();
    assert_eq!(requests.len(), 2);
    let turn = |request: &str| -> Value {
        let sent: Value = serde_json::from_str(body(request)).expect("a JSON body");
        sent["messages"][1]["content"].clone()
    };
    let (first, second) = (turn(&requests[0]), turn(&requests[1]));
    let (first, second) = (first.as_str().unwrap(), second.as_str().unwrap());
    assert!(
        first.starts_with("The task:\nopen Ana's message\n"),
        "{first}"
    );
    assert!(!first.contains("What became of your last reply"), "{first}");
    assert!(
        second.contains("What became of your last reply"),
        "{second}"
    );
    assert!(second.contains("click #7"), "{second}");
    // The timing log names the model by its word, and nothing of where it
    // is or of its key.
    let start: Value = serde_json::from_str(ran.log.lines().next().unwrap()).unwrap();
    assert_eq!(start["model"], "openai-compatible");
    assert!(!ran.log.contains("127.0.0.1") && !ran.log.contains("chat"));
    // A reply of this model has no way that is told apart from its time.
    let step: Value = serde_json::from_str(ran.log.lines().nth(1).unwrap()).unwrap();
    assert_eq!(step["transport_us"], Value::Null);
    assert!(step["inference_us"].is_u64());
}

#[test]
fn an_endpoint_that_is_busy_or_breaks_off_is_asked_again() {
    // Busy, an answer cut short, then a reply; then a refusal, which ends
    // the run at once.
    let short = b"HTTP/1.1 200 OK\r\ncontent-length: 500\r\n\r\n{\"choices\"";
    let server = Server::new(vec![
        Answer::with("503 Busy", &[], b"{}"),
        Answer::Says(short.to_vec()),
        Answer::completion("click #7"),
        Answer::with("401 Unauthorized", &[], b"{}"),
    ]);
    let mut platform = desktop();
    let ran = run("again", &server, &mut platform);
    assert_eq!(server.requests().len(), 4);
    let pressed = Received::Action(ElementHandle(7), ElementAction::Press);
    assert_eq!(platform.received(), [pressed]);
    let data = ran.outcome.to_json();
    assert_eq!(data["steps"].as_array().map(Vec::len), Some(1));
    let message = data["end"]["message"].as_str().unwrap();
    assert!(message.contains("answered 401"), "{message}");
    assert!(!message.contains("run.retries"), "{message}");
}

#[test]
fn the_key_is_in_no_output_of_a_run_that_passes_or_fails() {
    // A run that is done, and one that an endpoint ends by saying the key
    // back in its error, as JSON may write it: `+` as its escape.
    let done = Server::new(vec![Answer::completion("done \"nothing to do\"")]);
    let escaped = KEY.replace('+', "\\u002B");
    let echo = format!(r#"{{"error":{{"message":"Incorrect API key provided: {escaped}"}}}}"#);
    let refused = Server::new(vec![Answer::with("401 Unauthorized", &[], echo.as_bytes())]);
    let broken = || Answer::with("500 Broken", &[], echo.as_bytes());
    let broken = Server::new(vec![broken(), broken(), broken()]);
    for (name, server, state) in [
        ("passes", &done, "done"),
        ("refused", &refused, "model"),
        ("broken", &broken, "model"),
    ] {
        let mut platform = desktop();
        let ran = run(name, server, &mut platform);
        assert_eq!(ran.outcome.to_json()["end"]["state"], state);
        // The endpoint was sent the key, so the search below could find it.
        assert!(server.requests()[0].contains(KEY));
        let outputs = ran.every_output();
        assert!(outputs.contains("open Ana's message"), "{outputs}");
        assert!(!outputs.contains(KEY), "{outputs}");
        assert!(!outputs.contains("sk-made-up"), "{outputs}");
        assert!(!outputs.contains("Incorrect API key"), "{outputs}");
        // A run the endpoint ended says its status, in each output.
        let status = ["the endpoint answered 401", "the endpoint answered 500"];
        let said = status
            .iter()
            .any(|status| outputs.matches(status).count() >= 3);
        assert_eq!(said, state == "model", "{outputs}");
    }
}

#[test]
fn an_error_shows_nothing_the_endpoint_wrote_while_a_key_is_sent() {
    // The key said back as it is, as JSON may write it (`\/`, `\u002B`), as
    // an address writes it, and with its middle cut out.
    let masked = format!("{}****{}", &KEY[..12], &KEY[KEY.len() - 4..]);
    let echoes = [
        KEY.to_owned(),
        KEY.replace('/', "\\/"),
        KEY.replace('+', "\\u002B"),
        KEY.replace('/', "%2F").replace('+', "%2B"),
        masked,
    ];
    for echo in &echoes {
        let body = format!(r#"{{"error":{{"message":"Incorrect API key provided: {echo}"}}}}"#);
        // An answer that is no HTTP, which the client has words of its own
        // for.
        let odd = format!("HTTP/1.1 401 Incorrect {echo}\r\nIncorrect {echo}\r\n\r\n");
        for answer in [
            Answer::with("401 Unauthorized", &[], body.as_bytes()),
            Answer::with("500 Broken", &[], body.as_bytes()),
            Answer::with("200 OK", &[], body.as_bytes()),
            Answer::Says(odd.into_bytes()),
        ] {
            let error = answered(answer).expect_err("no reply");
            let (ModelError::Final(why) | ModelError::Transient(why)) = &error;
            assert!(!why.contains("Incorrect"), "{why}");
            assert!(!why.contains(echo.as_str()), "{why}");
            assert!(!why.contains(&KEY[..12]), "{why}");
        }
    }
}

#[test]
fn a_run_with_a_script_reads_no_key_and_asks_no_endpoint() {
    let server = Server::new(Vec::new());
    let config = format!(
        "[harness]\nname = \"openai-compatible\"\nmodel = \"some-model\"\n\
         base_url = \"{}\"\nkey_env = \"{KEY_ENV}\"\n",
        server.base()
    );
    let config = Temporary::new("own-key-script.toml", &config);
    let script = Temporary::new("own-key-script.txt", "fail \"no\"\n");
    let line = ["run", "open Ana's message", "--config"].map(str::to_owned);
    let line = line.into_iter().chain([config.path()]);
    let line = line.chain(["--script".to_owned(), script.path()]);
    let Ok(Cli::Run(args)) = parse(line) else {
        panic!("the arguments of run parse");
    };
    let key = |name: &str| -> Option<OsString> { panic!("{name} was read") };
    let mut platform = desktop();
    let ran = run_keyed(
        &args,
        None,
        Scripted::from_text,
        None,
        &key,
        |_: &Config, _| Ok(&mut platform as &mut dyn Platform),
    );
    assert_eq!(
        ran.expect("the run starts").to_json()["end"]["state"],
        "failed"
    );
    assert!(server.requests().is_empty());
}

#[test]
fn the_stop_key_ends_a_run_while_the_endpoint_holds_its_answer() {
    let server = Server::new(vec![Answer::Holds]);
    // The first read of the window starts the watch on the stop key. The
    // model's first looks at it see no press, for as long as a busy computer
    // may take to ask the endpoint, and the next one sees two.
    let mut platform = desktop();
    let start = Instant::now();
    for _ in 0..20 {
        platform.press(&[]);
    }
    platform.press(&[start, start + Duration::from_millis(300)]);
    let ran = run("stop", &server, &mut platform);

    let data = ran.outcome.to_json();
    assert_eq!(data["end"]["state"], "stopped", "{data}");
    assert_eq!(data["steps"].as_array().map(Vec::len), Some(0));
    // The endpoint was asked and held its answer, and the run did not wait
    // the 120 s a reply may take.
    assert_eq!(server.requests().len(), 1);
    assert!(start.elapsed() < Duration::from_secs(30));
    assert!(platform.received().is_empty());
}
