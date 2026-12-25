//! How a picture goes to an endpoint, in each of the two forms of API, and
//! what follows when its model refuses one. The endpoint is the stand-in of
//! `own_key_server`.

use offhand_core::brain::{Model, ModelError, Turn};
use offhand_core::config::{self, HarnessName};
use offhand_core::perception::{Bounds, Picture, Screenshot};
use offhand_core::platform::Captured;
use serde_json::{Value, json};

use super::key::no_store;
use super::own_key::OwnKey;
use super::own_key_server::{Answer, Server, body};
use super::own_key_tests::{TURN, settings, with_key};

fn picture() -> Picture {
    let bounds = Bounds {
        x: 0,
        y: 0,
        width: 2,
        height: 1,
    };
    let captured = Captured {
        bounds,
        width: 2,
        height: 1,
        rgb: vec![7; 6],
    };
    Picture {
        shot: Screenshot::new(captured, 2).expect("six bytes are two pixels"),
        base64: "UE5H".to_owned(),
        numbers: 0,
    }
}

fn model(server: &Server, name: HarnessName, efforts: &[&str]) -> OwnKey {
    let settings = config::Harness {
        name,
        pictures: true,
        efforts: efforts.iter().map(|&word| word.to_owned()).collect(),
        ..settings(&server.base())
    };
    OwnKey::new(&settings, &with_key, &no_store).expect("the settings name an endpoint")
}

fn ask(model: &mut OwnKey) -> Result<String, ModelError> {
    let picture = picture();
    let turn = Turn {
        // As the loop does: none is made for a model that takes none.
        picture: model.takes_pictures().then_some(&picture),
        ..TURN
    };
    model.reply(&turn, &mut || false)
}

/// The content of the user's message in each request.
fn content(server: &Server) -> Vec<Value> {
    let requests = server.requests();
    let sent = requests.iter().map(|request| {
        let sent: Value = serde_json::from_str(body(request)).expect("a JSON body");
        let messages = sent["messages"].as_array().expect("messages");
        messages.last().expect("the user's")["content"].clone()
    });
    sent.collect()
}

fn refused() -> Answer {
    let why = br#"{"error":{"message":"image input is not supported"}}"#;
    Answer::with("400 Bad Request", &[], why)
}

#[test]
fn each_form_of_api_is_sent_the_picture_as_it_takes_one_and_the_text_after_it() {
    let message = json!({
        "type": "message",
        "content": [{ "type": "text", "text": "click #7" }],
        "stop_reason": "end_turn",
    });
    let message = Answer::with("200 OK", &[], message.to_string().as_bytes());
    let url = json!({ "url": "data:image/png;base64,UE5H" });
    let source = json!({ "type": "base64", "media_type": "image/png", "data": "UE5H" });
    for (name, answer, image) in [
        (
            HarnessName::OpenaiCompatible,
            Answer::completion("click #7"),
            json!({ "type": "image_url", "image_url": url }),
        ),
        (
            HarnessName::Anthropic,
            message,
            json!({ "type": "image", "source": source }),
        ),
    ] {
        let server = Server::new(vec![answer]);
        let mut model = model(&server, name, &[]);
        assert_eq!(ask(&mut model).as_deref(), Ok("click #7"));
        let picture = picture();
        let turn = Turn {
            picture: Some(&picture),
            ..TURN
        };
        let text = turn.message();
        assert!(text.contains("It is 2 pixels wide and 1 high."), "{text}");
        let text = json!({ "type": "text", "text": text });
        assert_eq!(content(&server), [json!([image, text])]);
    }
}

#[test]
fn a_model_that_refuses_a_picture_gets_the_same_turn_as_text_and_no_other_picture() {
    let server = Server::new(vec![
        refused(),
        Answer::completion("click #7"),
        Answer::completion("click #8"),
    ]);
    let mut model = model(&server, HarnessName::OpenaiCompatible, &[]);
    assert_eq!(ask(&mut model).as_deref(), Ok("click #7"));
    assert!(!model.takes_pictures());
    assert_eq!(ask(&mut model).as_deref(), Ok("click #8"));
    // The text of the turn that went without says nothing of a picture.
    let text = Value::from(TURN.message());
    let content = content(&server);
    assert!(content[0].is_array());
    assert_eq!(content[1..], [text.clone(), text]);
}

#[test]
fn a_refusal_that_was_of_the_effort_leaves_the_pictures_on() {
    let server = Server::new(vec![
        refused(),
        refused(),
        Answer::completion("click #7"),
        Answer::completion("click #8"),
    ]);
    let mut model = model(&server, HarnessName::OpenaiCompatible, &["minimal", "low"]);
    assert_eq!(ask(&mut model).as_deref(), Ok("click #7"));
    assert!(model.takes_pictures());
    assert_eq!(ask(&mut model).as_deref(), Ok("click #8"));
    let pictured: Vec<bool> = content(&server).iter().map(Value::is_array).collect();
    assert_eq!(pictured, [true, false, false, true]);
}

#[test]
fn an_error_that_is_no_refusal_is_told_and_not_asked_again_without_the_picture() {
    let server = Server::new(vec![Answer::with("503 Busy", &[], b"")]);
    let mut model = model(&server, HarnessName::OpenaiCompatible, &[]);
    assert!(matches!(ask(&mut model), Err(ModelError::Transient(_))));
    assert!(model.takes_pictures());
    assert_eq!(server.requests().len(), 1);
}
