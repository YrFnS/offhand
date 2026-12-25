//! The least thinking a model accepts is asked for, and what it refused is
//! not asked for again. The endpoint is the stand-in of `own_key_server`.

use offhand_core::brain::{Model, ModelError};
use offhand_core::config;
use serde_json::Value;

use super::key::no_store;
use super::own_key::OwnKey;
use super::own_key_server::{Answer, Server, body};
use super::own_key_tests::{TURN, settings, with_key};

/// A model that asks `server` with the words `efforts`.
fn model(server: &Server, efforts: &[&str]) -> OwnKey {
    let settings = config::Harness {
        efforts: efforts.iter().map(|&word| word.to_owned()).collect(),
        ..settings(&server.base())
    };
    OwnKey::new(&settings, &with_key, &no_store).expect("the settings name an endpoint")
}

fn ask(model: &mut OwnKey) -> Result<String, ModelError> {
    model.reply(&TURN, &mut || false)
}

/// The word each request held, and the same body but for it.
fn words(server: &Server) -> Vec<Option<String>> {
    let requests = server.requests();
    let mut bodies: Vec<Value> = requests
        .iter()
        .map(|request| serde_json::from_str(body(request)).expect("a JSON body"))
        .collect();
    let words = bodies
        .iter_mut()
        .map(|body| body.as_object_mut()?.remove("reasoning_effort"))
        .map(|word| word.and_then(|word| word.as_str().map(str::to_owned)))
        .collect();
    assert!(bodies.windows(2).all(|two| two[0] == two[1]), "{bodies:?}");
    words
}

fn some(word: &str) -> Option<String> {
    Some(word.to_owned())
}

fn refused() -> Answer {
    let why = br#"{"error":{"message":"reasoning_effort is not supported"}}"#;
    Answer::with("400 Bad Request", &[], why)
}

#[test]
fn the_first_word_a_model_accepts_is_asked_for_in_every_turn() {
    let server = Server::new(vec![
        Answer::completion("click #7"),
        Answer::completion("click #8"),
    ]);
    let mut model = model(&server, &["minimal", "low"]);
    assert_eq!(ask(&mut model).as_deref(), Ok("click #7"));
    assert_eq!(ask(&mut model).as_deref(), Ok("click #8"));
    assert_eq!(words(&server), [some("minimal"), some("minimal")]);
}

#[test]
fn a_word_a_model_refuses_is_not_asked_for_again() {
    let server = Server::new(vec![
        refused(),
        Answer::completion("click #7"),
        Answer::completion("click #8"),
    ]);
    let mut model = model(&server, &["minimal", "low"]);
    assert_eq!(ask(&mut model).as_deref(), Ok("click #7"));
    assert_eq!(ask(&mut model).as_deref(), Ok("click #8"));
    assert_eq!(words(&server), [some("minimal"), some("low"), some("low")]);
}

#[test]
fn a_model_that_refuses_each_word_is_asked_with_none() {
    let server = Server::new(vec![
        refused(),
        Answer::with("422 Unprocessable", &[], b"{}"),
        Answer::completion("click #7"),
        Answer::completion("click #8"),
    ]);
    let mut model = model(&server, &["minimal", "low"]);
    assert_eq!(ask(&mut model).as_deref(), Ok("click #7"));
    assert_eq!(ask(&mut model).as_deref(), Ok("click #8"));
    assert_eq!(words(&server), [some("minimal"), some("low"), None, None]);
}

#[test]
fn a_refusal_that_is_not_of_the_word_ends_the_reply_as_it_did() {
    // Refused with no word too: what is wrong is something else.
    let server = Server::new(vec![refused(), refused()]);
    let Err(ModelError::Final(why)) = ask(&mut model(&server, &["low"])) else {
        panic!("a final error");
    };
    assert!(why.starts_with("the endpoint answered 400"), "{why}");
    assert_eq!(words(&server), [some("low"), None]);
    // A key that is wrong, or a model there is not, is no question of it.
    for status in ["401 Unauthorized", "404 Not Found", "503 Busy"] {
        let server = Server::new(vec![Answer::with(status, &[], b"{}")]);
        assert!(ask(&mut model(&server, &["low"])).is_err());
        assert_eq!(words(&server), [some("low")], "{status}");
    }
    // Nor is a turn that is refused once the word was accepted.
    let server = Server::new(vec![Answer::completion("click #7"), refused()]);
    let mut model = model(&server, &["low"]);
    assert!(ask(&mut model).is_ok());
    assert!(ask(&mut model).is_err());
    assert_eq!(server.requests().len(), 2);
}

#[test]
fn the_stop_key_ends_a_try_that_is_held() {
    let server = Server::new(vec![refused(), Answer::Holds]);
    let mut model = model(&server, &["low"]);
    let stopped = model.reply(&TURN, &mut || server.requests().len() == 2);
    let Err(ModelError::Final(why)) = stopped else {
        panic!("a final error");
    };
    assert!(why.starts_with("the person stopped"), "{why}");
}
