//! An endpoint as the model of a run: what one request holds and where it
//! goes, and what each way an answer can fail comes to. The endpoint these
//! tests ask is a stand-in that they start on this computer's own address
//! (see `own_key_server`).

use std::ffi::OsString;
use std::process::Command;
use std::time::{Duration, Instant};

use offhand_core::brain::{Model, ModelError, Turn};
use offhand_core::config::{self, HarnessName};
use serde_json::{Value, json};

use super::harness::REPLY_BYTES_MOST;
use super::key::no_store;
use super::own_key::OwnKey;
use super::own_key_server::{Answer, Server, body, closed_port, header, header_names};

/// A made-up key. No service knows it.
pub(super) const KEY: &str = "sk-made-up-0123456789/abc+XYZ";

/// The variable the tests name for it.
pub(super) const KEY_ENV: &str = "OFFHAND_TEST_OWN_KEY";

/// The variable that tells this test program to ask the endpoint at the
/// address it holds (see `a_proxy_of_the_environment_is_not_asked`).
const ASKS: &str = "OFFHAND_TEST_OWN_KEY_ASKS";

pub(super) const TURN: Turn<'static> = Turn {
    instructions: "RULES-OF-THE-LOOP\nand the person's notes",
    task: "THE-TASK \"quoted\"",
    earlier: "",
    answer: "",
    screen: "#1 button \"THE-SCREEN\"",
    picture: None,
};

/// What an error ends with when the endpoint wrote more than is shown.
const NOT_SHOWN: &str = ". The rest is not shown while a key is sent (harness.key_env), since an \
                         answer may say the key back";

/// The settings that name the stand-in at `base`, with the key's variable,
/// and ask for no effort: `effort_tests` has that.
pub(super) fn settings(base: &str) -> config::Harness {
    config::Harness {
        name: HarnessName::OpenaiCompatible,
        model: "some-model".to_owned(),
        base_url: base.to_owned(),
        key_env: KEY_ENV.to_owned(),
        efforts: Vec::new(),
        reply_millis: 30_000,
        ..config::Harness::default()
    }
}

/// The environment of a person who set the key.
pub(super) fn with_key(name: &str) -> Option<OsString> {
    assert_eq!(name, KEY_ENV, "no other variable is read");
    Some(KEY.into())
}

/// One reply of the endpoint `settings` names.
fn ask(settings: &config::Harness) -> Result<String, ModelError> {
    let mut model =
        OwnKey::new(settings, &with_key, &no_store).expect("the settings name an endpoint");
    model.reply(&TURN, &mut || false)
}

/// What a stand-in that answers with `answer` makes of one reply that is
/// asked with the key.
pub(super) fn answered(answer: Answer) -> Result<String, ModelError> {
    let server = Server::new(vec![answer]);
    ask(&settings(&server.base()))
}

/// The same, asked with no key: the settings name no variable.
pub(super) fn answered_unkeyed(answer: Answer) -> Result<String, ModelError> {
    let server = Server::new(vec![answer]);
    let unnamed = config::Harness {
        key_env: String::new(),
        ..settings(&server.base())
    };
    let none = |name: &str| -> Option<OsString> { panic!("{name} was read") };
    let mut model = OwnKey::new(&unnamed, &none, &no_store).expect("an endpoint");
    model.reply(&TURN, &mut || false)
}

#[test]
fn one_request_holds_the_rules_the_turn_and_the_model_and_the_key_in_one_header() {
    let server = Server::new(vec![Answer::completion("\n click #7\n\n")]);
    let reply = ask(&settings(&server.base()));
    assert_eq!(reply.as_deref(), Ok("click #7"));

    let requests = server.requests();
    let [request] = requests.as_slice() else {
        panic!("one request: {requests:?}");
    };
    let first = request.lines().next().unwrap_or_default();
    assert_eq!(first, "POST /v1/chat/completions HTTP/1.1");
    // Nothing else of this computer: no cookie, no name of the machine or
    // its user, no other variable of the environment.
    assert_eq!(
        header_names(request),
        [
            "accept",
            "authorization",
            "content-length",
            "content-type",
            "host",
            "user-agent"
        ]
    );
    let host = format!("127.0.0.1:{}", server.port);
    assert_eq!(header(request, "host"), Some(host));
    assert_eq!(header(request, "accept").as_deref(), Some("*/*"));
    let agent = concat!("offhand/", env!("CARGO_PKG_VERSION"));
    assert_eq!(header(request, "user-agent").as_deref(), Some(agent));
    let json = Some("application/json");
    assert_eq!(header(request, "content-type").as_deref(), json);
    // The key is in its header and nowhere else.
    let key = format!("Bearer {KEY}");
    assert_eq!(header(request, "authorization"), Some(key));
    assert_eq!(request.matches(KEY).count(), 1);
    // The body is the model's name, the two messages and nothing more: no
    // tool, no picture, no setting of the model's when none is asked for.
    let sent: Value = serde_json::from_str(body(request)).expect("a JSON body");
    let wanted = json!({
        "model": "some-model",
        "messages": [
            { "role": "system", "content": TURN.instructions },
            { "role": "user", "content": TURN.message() },
        ],
        "stream": false,
    });
    assert_eq!(sent, wanted);
}

#[test]
fn no_key_is_read_or_sent_when_no_variable_is_named() {
    let server = Server::new(vec![Answer::completion("click #7")]);
    let unnamed = config::Harness {
        key_env: String::new(),
        // A base that ends with `/` names the same route.
        base_url: format!("{}/", server.base()),
        ..settings("")
    };
    let none = |name: &str| -> Option<OsString> { panic!("{name} was read") };
    let mut model = OwnKey::new(&unnamed, &none, &no_store).expect("an endpoint");
    assert_eq!(model.reply(&TURN, &mut || false).as_deref(), Ok("click #7"));
    let requests = server.requests();
    assert_eq!(header(&requests[0], "authorization"), None);
    let first = requests[0].lines().next().unwrap_or_default();
    assert_eq!(first, "POST /v1/chat/completions HTTP/1.1");
    // A harness and nothing are no endpoint.
    for name in [HarnessName::None, HarnessName::Claude, HarnessName::Codex] {
        let other = config::Harness {
            name,
            ..settings("")
        };
        assert!(OwnKey::new(&other, &none, &no_store).is_none());
    }
}

#[test]
fn a_key_that_is_missing_or_is_no_key_sends_nothing_and_is_not_shown() {
    let server = Server::new(Vec::new());
    let named = settings(&server.base());
    let odd = "sk-\u{1b}[31m-made-up";
    for (value, says) in [
        (None, "the environment has no variable"),
        (Some(""), "holds no key"),
        (Some("  \t"), "holds no key"),
        (Some("sk made up"), "holds no key"),
        (Some("sk-made-up\nx-other: 1"), "holds no key"),
        (Some(odd), "holds no key"),
    ] {
        let variable = |_: &str| value.map(OsString::from);
        let mut model = OwnKey::new(&named, &variable, &no_store).expect("an endpoint");
        let error = model.reply(&TURN, &mut || false).expect_err("no key");
        let ModelError::Final(why) = &error else {
            panic!("{error:?}");
        };
        assert!(why.contains(says), "{why}");
        assert!(
            why.contains("`OFFHAND_TEST_OWN_KEY` (harness.key_env)"),
            "{why}"
        );
        assert!(value.is_none_or(|value| value.trim().is_empty() || !why.contains(value)));
    }
    assert!(server.requests().is_empty(), "something was sent");
    // The blank a shell leaves at either end of a value is not the key's.
    let server = Server::new(vec![Answer::completion("click #7")]);
    let padded = |_: &str| Some(OsString::from(format!(" {KEY}\r\n")));
    let mut model =
        OwnKey::new(&settings(&server.base()), &padded, &no_store).expect("an endpoint");
    assert!(model.reply(&TURN, &mut || false).is_ok());
    let key = format!("Bearer {KEY}");
    assert_eq!(header(&server.requests()[0], "authorization"), Some(key));
}

#[test]
fn an_error_status_ends_the_reply_with_the_status() {
    let busy = r#"{"error":{"message":"The server is overloaded"}}"#;
    let with = |status: &str| answered(Answer::with(status, &[], busy.as_bytes()));
    let said = |status: &str| format!("the endpoint answered {}{NOT_SHOWN}", &status[..3]);
    // Asking again may work when the service was busy or broke.
    let busy_ones = [
        "500 Internal Server Error",
        "408 Late",
        "429 Too Many",
        "503 Busy",
    ];
    for status in busy_ones {
        assert_eq!(with(status), Err(ModelError::Transient(said(status))));
    }
    // It will not when the key, the model's name or the request is wrong.
    for status in [
        "401 Unauthorized",
        "400 Bad",
        "403 Forbidden",
        "404 Not Found",
    ] {
        assert_eq!(with(status), Err(ModelError::Final(said(status))));
    }
    // An answer with no body has nothing that is not shown.
    let bare = answered(Answer::with("401 Unauthorized", &[], b""));
    let said = "the endpoint answered 401".to_owned();
    assert_eq!(bare, Err(ModelError::Final(said)));
}

#[test]
fn an_answer_to_a_request_with_no_key_shows_a_bounded_start() {
    let busy = r#"{"error":{"message":"The server is overloaded"}}"#;
    let broken = answered_unkeyed(Answer::with("500 Broken", &[], busy.as_bytes()));
    let said = format!("the endpoint answered 500. Its answer starts: {busy}");
    assert_eq!(broken, Err(ModelError::Transient(said)));
    // Long, and with what could rewrite a terminal's line.
    let long = format!("\u{1b}[2Jgone\r\n{}", "x".repeat(5000));
    let long = answered_unkeyed(Answer::with("400 Bad", &[], long.as_bytes()));
    let Err(ModelError::Final(why)) = long else {
        panic!("a final error");
    };
    assert!(
        why.contains("Its answer starts: \\u{1b}[2Jgone\\u{d}\\u{a}xxx"),
        "{why}"
    );
    assert!(!why.chars().any(char::is_control), "{why:?}");
    assert!(why.chars().count() < 300, "{}", why.chars().count());
}

#[test]
fn an_answer_that_is_no_reply_ends_the_reply() {
    let fixed = |body: &[u8]| match answered(Answer::with("200 OK", &[], body)) {
        Err(ModelError::Final(why)) => why,
        other => panic!("{other:?}"),
    };
    // More than a reply may hold: the rest is not read.
    let much = vec![b' '; REPLY_BYTES_MOST + 1];
    let said = "the endpoint answered 200 with more than the 1048576 bytes a reply may hold, and \
                the rest was not read";
    assert_eq!(fixed(&much), said);
    // Not JSON, and JSON that is no chat completion.
    let no_completion = "the endpoint answered 200 with what is no chat completion (is \
                         harness.base_url the address of its API?)";
    let page = b"<html><body>Welcome</body></html>";
    assert_eq!(fixed(page), format!("{no_completion}{NOT_SHOWN}"));
    let unkeyed = answered_unkeyed(Answer::with("200 OK", &[], page));
    let said = format!("{no_completion}. Its answer starts: <html><body>Welcome</body></html>");
    assert_eq!(unkeyed, Err(ModelError::Final(said)));
    for body in [
        &b"{\"choices\":"[..],
        b"{}",
        b"{\"choices\":[]}",
        b"[1,2]",
        b"",
    ] {
        assert!(fixed(body).starts_with(no_completion));
    }
    // A completion with no text.
    for content in [json!(""), json!(" \n"), Value::Null, json!(["part"])] {
        let body = json!({ "choices": [{ "message": { "content": content } }] }).to_string();
        let empty = answered(Answer::with("200 OK", &[], body.as_bytes()));
        let said = "the endpoint answered 200 with a message that holds no text";
        assert_eq!(empty, Err(ModelError::Transient(said.to_owned())));
    }
    // The most a reply may hold is read whole.
    let reply = "x".repeat(REPLY_BYTES_MOST - 200);
    assert_eq!(answered(Answer::completion(&reply)), Ok(reply));
}

#[test]
fn an_answer_that_sends_the_request_on_is_not_followed() {
    let other = Server::new(vec![Answer::completion("click #7")]);
    let there = format!("location: {}/chat/completions", other.base());
    for status in [
        "301 Moved",
        "302 Found",
        "307 Temporary Redirect",
        "308 Permanent",
    ] {
        let error = answered(Answer::with(status, &[&there], b"{}")).expect_err(status);
        let code = &status[..3];
        let said = format!(
            "the endpoint answered {code}, which sends the request on to another address, and \
             offhand follows none: the window's text goes only to the host harness.base_url names"
        );
        assert_eq!(error, ModelError::Final(said));
    }
    // Neither the turn nor the key went to the other address.
    assert!(other.requests().is_empty(), "{:?}", other.requests());
}

#[test]
fn an_endpoint_that_never_answers_or_is_not_there_ends_the_reply() {
    let server = Server::new(vec![Answer::Holds]);
    let impatient = config::Harness {
        reply_millis: 300,
        ..settings(&server.base())
    };
    let started = Instant::now();
    let said = "the endpoint gave no reply in 300 ms (harness.reply_millis), and the request \
                was given up";
    assert_eq!(ask(&impatient), Err(ModelError::Transient(said.to_owned())));
    assert!(started.elapsed() < Duration::from_secs(20));
    assert_eq!(server.requests().len(), 1);

    // A port that nothing listens on.
    let nowhere = settings(&format!("http://127.0.0.1:{}/v1", closed_port()));
    let Err(ModelError::Transient(why)) = ask(&nowhere) else {
        panic!("a transient error");
    };
    // With a key, the kind of the error in the standard library's words.
    let said = "the endpoint (harness.base_url) was not reached, or its answer broke off: \
                connection refused";
    assert_eq!(why, said);
}

#[test]
fn the_stop_key_ends_the_wait_for_an_answer_that_is_held() {
    let server = Server::new(vec![Answer::Holds]);
    let mut model =
        OwnKey::new(&settings(&server.base()), &with_key, &no_store).expect("an endpoint");
    let (started, mut looks) = (Instant::now(), 0);
    // The person stops the session at the fourth look.
    let stopped = model.reply(&TURN, &mut || {
        looks += 1;
        looks >= 4
    });
    let said = "the person stopped the session while the endpoint was asked, and its answer is \
                not read";
    assert_eq!(stopped, Err(ModelError::Final(said.to_owned())));
    // Long before the reply would have been given up on, at 30 s.
    assert!(started.elapsed() < Duration::from_secs(10));
    assert_eq!(looks, 4);
}

/// The person's environment names a proxy, which offhand was not told of:
/// the request goes to the endpoint itself, and the key is the one the
/// real environment holds. The environment is this test program's, started
/// again, since a test cannot change its own.
#[test]
fn a_proxy_of_the_environment_is_not_asked() {
    if let Some(base) = std::env::var_os(ASKS) {
        let settings = settings(&base.to_string_lossy());
        let read = |name: &str| std::env::var_os(name);
        let mut model = OwnKey::new(&settings, &read, &no_store).expect("an endpoint");
        assert_eq!(model.reply(&TURN, &mut || false).as_deref(), Ok("click #7"));
        return;
    }
    let server = Server::new(vec![Answer::completion("click #7")]);
    let proxy = Server::new(vec![Answer::completion("done \"from the proxy\"")]);
    let through = format!("http://127.0.0.1:{}", proxy.port);
    let mut again = Command::new(std::env::current_exe().expect("this program"));
    again.args([
        "run::own_key_tests::a_proxy_of_the_environment_is_not_asked",
        "--exact",
    ]);
    again.env(ASKS, server.base()).env(KEY_ENV, KEY);
    for name in ["ALL_PROXY", "HTTP_PROXY", "HTTPS_PROXY"] {
        again.env(name, &through).env(name.to_lowercase(), &through);
    }
    again.env_remove("NO_PROXY").env_remove("no_proxy");
    let ended = again.output().expect("this program starts again");
    assert!(
        ended.status.success(),
        "{}",
        String::from_utf8_lossy(&ended.stdout)
    );
    assert!(proxy.requests().is_empty(), "{:?}", proxy.requests());
    let key = format!("Bearer {KEY}");
    assert_eq!(header(&server.requests()[0], "authorization"), Some(key));
}
