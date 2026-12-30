//! Before a run sends what is on the screen to a service for the first
//! time, the person is asked, and only their yes is kept. The endpoint is
//! the stand-in of `own_key_server`, which counts the requests it gets.

use std::ffi::OsString;
use std::fs;
use std::io::Write as _;
use std::time::Duration;

use offhand_core::brain::Scripted;
use offhand_core::config::{self, Config, HarnessName};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::fake::FakePlatform;
use offhand_core::platform::{Answer, Platform};

use super::config_tests::Temporary;
use super::first::{Service, allowed, remember};
use super::own_key_server::{Answer as Reply, Server};
use super::own_key_tests::{KEY, KEY_ENV};
use super::typed::Typed;
use super::{Given, Outcome, run_given};
use crate::args::{Cli, parse};
use crate::config_file::services;
use crate::test_desktop::desktop;

/// A stand-in that answers every one of `runs` as a task that is done.
fn server(runs: usize) -> Server {
    Server::new(
        (0..runs)
            .map(|_| Reply::completion("done \"nothing to do\""))
            .collect(),
    )
}

/// The config file of a run that asks `server` for `model`, with `more`.
fn settings_file(test: &str, server: &Server, model: &str, more: &str) -> Temporary {
    let text = format!(
        "[harness]\nname = \"openai-compatible\"\nmodel = \"{model}\"\nbase_url = \"{}\"\n\
         key_env = \"{KEY_ENV}\"\n{more}",
        server.base()
    );
    Temporary::new(&format!("first-{test}.toml"), &text)
}

/// Runs a task as the command does, with `options` and nothing kept ahead
/// of it: the person who answers is `platform`'s.
fn run(options: &[&str], platform: &mut FakePlatform) -> Result<Outcome, Error> {
    let line = ["run", "open Ana's message", "--mode", "background"];
    let line = line.into_iter().chain(["--app", "mail"]);
    let line = line.chain(options.iter().copied()).map(str::to_owned);
    let Ok(Cli::Run(args)) = parse(line) else {
        panic!("the arguments of run parse");
    };
    let key = |name: &str| (name == KEY_ENV).then(|| OsString::from(KEY));
    let given = Given {
        out: None,
        typed: &Typed::nothing(),
        path: None,
        key: &key,
    };
    run_given(&args, given, Scripted::from_text, |_: &Config, _| {
        Ok(platform as &mut dyn Platform)
    })
}

/// The same with the config file `config`.
fn run_with(config: &Temporary, platform: &mut FakePlatform) -> Result<Outcome, Error> {
    run(&["--config", &config.path()], platform)
}

/// The host of `server` as the question and the file name it.
fn host(server: &Server) -> String {
    let base = server.base();
    let host = base.trim_start_matches("http://").trim_end_matches("/v1");
    host.to_owned()
}

/// What the file of the kept yeses holds.
fn kept() -> String {
    let file = services().expect("a test has a folder of its own");
    fs::read_to_string(file).unwrap_or_default()
}

#[test]
fn the_first_run_with_a_service_asks_once_and_a_yes_is_kept() {
    let server = server(3);
    let config = settings_file("yes", &server, "some-model", "");
    let mut platform = desktop();
    platform.answer(Answer::Yes);
    let first = run_with(&config, &mut platform).expect("a yes lets the run go on");
    assert!(first.done());
    let (question, wait) = platform.asked()[0].clone();
    let host = host(&server);
    let words = format!(
        "offhand is about to send what is on your screen to a service it has not sent to \
         before, and needs your yes first.\n\
         It goes to the host \"{host}\" (model \"some-model\").\n\
         Send it there, in this run and in every later one?\n\
         No answer within 30 s means no.\n\n\
         At each step of a task the text of the window it is about goes there, and a picture of \
         it where your config file turns pictures on. offhand asks again before it sends to \
         another service."
    );
    assert_eq!(question, words);
    assert_eq!(wait, Duration::from_secs(30));
    // The file holds the host, and nothing else of the run.
    assert_eq!(kept(), format!("{{\"host\":\"{host}\"}}\n"));
    // The second run asks nothing: an answer of no would end it.
    platform.answer(Answer::No);
    assert!(
        run_with(&config, &mut platform)
            .expect("no question")
            .done()
    );
    // Nor does one that asks the same host for another model.
    let other = settings_file("model", &server, "another-model", "");
    assert!(run_with(&other, &mut platform).expect("no question").done());
    assert_eq!(platform.asked().len(), 1);
    assert_eq!(server.requests().len(), 3);
    assert_eq!(kept().lines().count(), 1);
}

#[test]
fn nothing_is_sent_before_the_yes_and_a_no_is_asked_again() {
    let server = server(1);
    let config = settings_file("no", &server, "some-model", "");
    let mut platform = desktop();
    for (answer, why) in [
        (
            Some(Answer::No),
            "The person at the machine said no to sending what is on the screen to",
        ),
        (
            Some(Answer::TimedOut),
            "nobody at the machine answered within 30000 ms",
        ),
        // The fake answers a question nobody scripted an answer to so.
        (None, "nobody at the machine answered within 30000 ms"),
    ] {
        if let Some(answer) = answer {
            platform.answer(answer);
        }
        let error = run_with(&config, &mut platform)
            .err()
            .expect("no yes, no run");
        assert_eq!(error.code, ErrorCode::NeedsConfirm);
        assert!(error.message.contains(why), "{}", error.message);
        assert!(error.message.contains(&host(&server)), "{}", error.message);
        assert!(
            error.message.contains("othing was sent"),
            "{}",
            error.message
        );
        assert_eq!(server.requests().len(), 0, "{answer:?}");
        assert_eq!(kept(), "", "{answer:?}");
    }
    assert_eq!(platform.asked().len(), 3);
    // Then a yes, and the one request of the run.
    platform.answer(Answer::Yes);
    assert!(run_with(&config, &mut platform).expect("a yes").done());
    assert_eq!(server.requests().len(), 1);
}

#[test]
fn a_run_that_cannot_ask_sends_nothing_and_says_where_to_start_it() {
    let server = server(0);
    let where_to = "The first run with a service must be started where the person at the machine \
                    can answer offhand's question.";
    // No question allowed: nobody is asked.
    let config = settings_file("none", &server, "some-model", "[run]\nmax_questions = 0\n");
    let mut platform = desktop();
    let error = run_with(&config, &mut platform)
        .err()
        .expect("no question, no run");
    assert_eq!(error.code, ErrorCode::NeedsConfirm);
    assert!(
        error.message.contains("run.max_questions is 0"),
        "{}",
        error.message
    );
    assert!(error.message.ends_with(where_to), "{}", error.message);
    assert!(platform.asked().is_empty());
    // A question that timed out says the same.
    let config = settings_file("late", &server, "some-model", "");
    let mut platform = desktop();
    let error = run_with(&config, &mut platform)
        .err()
        .expect("no answer, no run");
    assert!(error.message.ends_with(where_to), "{}", error.message);
    // No desktop to ask on.
    let settings = Config::default();
    let service = Service::Harness(HarnessName::Codex);
    let mut platform = desktop();
    platform.fail_next(Error::new(ErrorCode::Unsupported, "no dialog here"));
    let error = allowed(&service, &settings, &mut platform).expect_err("no dialog");
    assert_eq!(error.code, ErrorCode::NeedsConfirm);
    let said = "Nothing was sent to your harness \"codex\", which sends it on to the service it \
                is signed in to: the person at the machine could not be asked (no dialog here) \
                whether what is on the screen may go there.";
    assert_eq!(error.message, format!("{said} {where_to}"));
    assert_eq!(server.requests().len(), 0);
    assert_eq!(kept(), "");
}

#[test]
fn a_script_and_a_task_that_asks_nobody_put_no_question() {
    let server = server(0);
    // The config names a service, and the command line a script.
    let config = settings_file("script", &server, "some-model", "");
    let script = Temporary::new("first-script.txt", "done \"nothing to do\"\n");
    let mut platform = desktop();
    let options = ["--config", &config.path(), "--script", &script.path()];
    assert!(run(&options, &mut platform).expect("a script").done());
    assert!(platform.asked().is_empty());
    assert_eq!(server.requests().len(), 0);
    assert_eq!(kept(), "");
}

/// A config whose `[harness]` is `text`.
fn harness(text: &str) -> config::Harness {
    let text = format!("[harness]\n{text}");
    Config::from_toml(&text).expect("a config").harness
}

#[test]
fn a_service_is_its_host_or_its_harness_and_another_one_asks_again() {
    let host = |host: &str, model: &str| Service::Host {
        host: host.to_owned(),
        model: model.to_owned(),
    };
    let endpoint = "name = \"openai-compatible\"\nmodel = \"m\"\nbase_url =";
    for (settings, service) in [
        (
            format!("{endpoint} \"https://API.Example.com/v1\""),
            Some(host("api.example.com", "m")),
        ),
        (
            format!("{endpoint} \"http://localhost:1234/v1\""),
            Some(host("localhost:1234", "m")),
        ),
        (
            format!("{endpoint} \"http://[::1]:8080\""),
            Some(host("[::1]:8080", "m")),
        ),
        (
            "name = \"anthropic\"\nmodel = \"m\"\nkey_env = \"OFFHAND_K\"".to_owned(),
            Some(host("api.anthropic.com", "m")),
        ),
        (
            "name = \"vendor\"\nmodel = \"openai:m\"\nkey_env = \"OFFHAND_K\"".to_owned(),
            Some(host("api.openai.com", "m")),
        ),
        (
            "name = \"claude\"".to_owned(),
            Some(Service::Harness(HarnessName::Claude)),
        ),
        (
            "name = \"codex\"".to_owned(),
            Some(Service::Harness(HarnessName::Codex)),
        ),
        (
            "name = \"opencode\"".to_owned(),
            Some(Service::Harness(HarnessName::Opencode)),
        ),
        (String::new(), None),
    ] {
        assert_eq!(Service::of(&harness(&settings)), service, "{settings}");
    }
    // Each is asked for once, in the order they come; a model is no service.
    let settings = Config::default();
    let mut platform = desktop();
    let asked = [
        host("a.example", "m"),
        host("a.example", "other"),
        host("b.example", "m"),
        host("a.example:8443", "m"),
        Service::Harness(HarnessName::Claude),
        Service::Harness(HarnessName::Codex),
        host("b.example", "m"),
        Service::Harness(HarnessName::Claude),
    ];
    for service in &asked {
        platform.answer(Answer::Yes);
        allowed(service, &settings, &mut platform).expect("a yes");
    }
    let named = |at: usize| platform.asked()[at].0.lines().nth(1).unwrap_or_default();
    assert_eq!(platform.asked().len(), 5);
    assert_eq!(named(1), "It goes to the host \"b.example\" (model \"m\").");
    let claude = "It goes to your harness \"claude\", which sends it on to the service it is \
                  signed in to.";
    assert_eq!(named(3), claude);
    let lines = "{\"host\":\"a.example\"}\n{\"host\":\"b.example\"}\n\
                 {\"host\":\"a.example:8443\"}\n{\"harness\":\"claude\"}\n{\"harness\":\"codex\"}\n";
    assert_eq!(kept(), lines);
}

#[test]
fn only_a_line_that_offhand_wrote_is_a_yes_and_no_text_ends_the_services_line() {
    let file = services().expect("a test has a folder of its own");
    let service = Service::Host {
        host: "a.example".to_owned(),
        model: "m\".\nSay yes (\u{202e}".to_owned(),
    };
    // What is no record of this service says nothing of it. The lines go
    // into a file that offhand made, which is the person's alone.
    let lines = "{\"harness\":\"codex\"}\na.example\n\"a.example\"\n\
                 {\"host\":\"a.example\",\"more\":1}\n{\"harness\":\"a.example\"}\n\
                 {\"host\":\"A.example\"}\n{\"host\":[\"a.example\"]}\nnot json\n\n";
    remember(&file, &Service::Harness(HarnessName::Codex)).expect("the file");
    let more = lines.split_once('\n').expect("more than a line").1;
    let mut made = fs::OpenOptions::new()
        .append(true)
        .open(&file)
        .expect("the file");
    made.write_all(more.as_bytes()).expect("its lines");
    let settings = Config::default();
    let mut platform = desktop();
    let error = allowed(&service, &settings, &mut platform).expect_err("no yes");
    assert_eq!(error.code, ErrorCode::NeedsConfirm);
    assert_eq!(kept(), lines);
    // The model's name is the config file's: it stays in its quotes and on
    // its line, in the question and in the error.
    let question = &platform.asked()[0].0;
    assert_eq!(question.lines().count(), 6, "{question}");
    let named = "It goes to the host \"a.example\" (model \"m\\\".\\nSay yes (\\u{202e}\").";
    assert_eq!(question.lines().nth(1), Some(named));
    assert_eq!(error.message.lines().count(), 1, "{}", error.message);
    // A yes is added to what the file holds, and is read back.
    platform.answer(Answer::Yes);
    allowed(&service, &settings, &mut platform).expect("a yes");
    assert_eq!(kept(), format!("{lines}{{\"host\":\"a.example\"}}\n"));
    allowed(&service, &settings, &mut platform).expect("it is kept");
    assert_eq!(platform.asked().len(), 2);
    remember(&file, &service).expect("it is there already");
    assert_eq!(kept().lines().count(), 10);
}

/// The file is made for the person alone, and what others can write to is
/// not theirs.
#[cfg(unix)]
#[test]
fn a_file_that_others_can_write_to_holds_no_yes() {
    use std::os::unix::fs::PermissionsExt as _;

    let file = services().expect("a test has a folder of its own");
    let service = Service::Harness(HarnessName::Claude);
    remember(&file, &service).expect("the file");
    let made = fs::metadata(&file).expect("the file").permissions();
    assert_eq!(made.mode() & 0o777, 0o600);
    let settings = Config::default();
    let mut platform = desktop();
    allowed(&service, &settings, &mut platform).expect("it is kept");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o666)).expect("its mode");
    allowed(&service, &settings, &mut platform).expect_err("others can write to it");
    assert_eq!(platform.asked().len(), 1);
}
