//! `offhand key`, with a key store and a person of a test's own.

use std::cell::RefCell;
use std::collections::HashMap;

use offhand_core::config::{Harness, HarnessName};
use offhand_core::error::{Error, ErrorCode};

use crate::args::{Cli, KeyArgs, KeyTask, parse};
use crate::keys::{System, run_on};

const KEY: &str = "sk-made-up-1";

/// What `args` print and the key store holds after, when the person types
/// `typed` and the store held `held`.
fn ran(
    args: &KeyArgs,
    harness: &Harness,
    typed: Option<&str>,
    held: &[(&str, &str)],
) -> (Result<String, Error>, Vec<(String, String)>) {
    let own = |text: &str| text.to_owned();
    let store: HashMap<String, String> = held.iter().map(|(at, key)| (own(at), own(key))).collect();
    let store = RefCell::new(store);
    let system = System {
        ask: &|question| {
            assert!(question.contains("not shown"), "{question}");
            Ok(typed.map(str::to_owned))
        },
        stored: &|place| Ok(store.borrow().get(place).cloned()),
        store: &|place, key| {
            store.borrow_mut().insert(own(place), own(key));
            Ok(())
        },
        remove: &|place| Ok(store.borrow_mut().remove(place).is_some()),
    };
    let said = run_on(args, harness, &system).map(|(text, data)| format!("{text}{data}"));
    let mut held: Vec<_> = store.into_inner().into_iter().collect();
    held.sort();
    (said, held)
}

fn args(task: KeyTask, of: Option<&str>) -> KeyArgs {
    KeyArgs {
        task,
        of: of.map(str::to_owned),
        config: None,
        json: false,
    }
}

fn set(of: Option<&str>, typed: Option<&str>) -> (Result<String, Error>, Vec<(String, String)>) {
    ran(&args(KeyTask::Set, of), &Harness::default(), typed, &[])
}

#[test]
fn a_typed_key_is_stored_for_the_host_it_goes_to_and_not_printed() {
    for (of, place) in [
        ("openai", "api.openai.com"),
        ("anthropic", "api.anthropic.com"),
        ("API.Example.com", "api.example.com"),
        ("localhost:8080", "localhost:8080"),
        ("[::1]:8080", "[::1]:8080"),
    ] {
        let (said, held) = set(Some(of), Some(" sk-made-up-1\t"));
        let said = said.unwrap();
        assert_eq!(held, [(place.to_owned(), KEY.to_owned())]);
        assert!(said.contains(place) && !said.contains("made-up"), "{said}");
    }
}

#[test]
fn with_no_service_named_it_is_the_one_of_the_config_file() {
    let harness = Harness {
        name: HarnessName::OpenaiCompatible,
        base_url: "https://Models.example.com:8443/v1".to_owned(),
        model: "m".to_owned(),
        key_store: true,
        ..Harness::default()
    };
    let (said, held) = ran(&args(KeyTask::Set, None), &harness, Some(KEY), &[]);
    assert_eq!(held[0].0, "models.example.com:8443");
    assert!(said.unwrap().contains("from now on"));
    let (said, held) = set(None, Some(KEY));
    assert!(held.is_empty() && said.unwrap_err().message.contains("names no endpoint"));
}

#[test]
fn what_is_no_key_is_not_stored_and_not_repeated() {
    for typed in [
        None,
        Some(""),
        Some("  "),
        Some("sk made up"),
        Some("sk-\u{e9}"),
    ] {
        let (said, held) = set(Some("openai"), typed);
        let error = said.unwrap_err();
        assert!(held.is_empty() && !error.message.contains("sk"), "{error}");
    }
}

#[test]
fn a_key_is_never_an_argument() {
    let read = |line: &str| parse(line.split(' ').map(str::to_owned));
    let key = "sk-proj-0123456789abcdefghij";
    for line in [
        format!("key set openai {key}"),
        format!("key {key}"),
        format!("key set openai --key={key}"),
    ] {
        let error = read(&line).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidArgs);
        assert!(!error.message.contains(key), "{error}");
    }
    // Given in the place of a service, it is no host either.
    let error = set(Some(key), Some(KEY)).0.unwrap_err();
    assert!(!error.message.contains(key), "{error}");
    let Ok(Cli::Key(read)) = read("key remove groq --config c.toml") else {
        panic!("no `key` line");
    };
    assert_eq!(
        (read.task, read.of.as_deref()),
        (KeyTask::Remove, Some("groq"))
    );
}

#[test]
fn a_key_is_removed_and_no_other() {
    let held = [("api.openai.com", KEY), ("api.groq.com", "other")];
    let remove = args(KeyTask::Remove, Some("openai"));
    let (said, left) = ran(&remove, &Harness::default(), None, &held);
    assert!(said.unwrap().contains("is removed"));
    assert_eq!(left, [("api.groq.com".to_owned(), "other".to_owned())]);
    let (said, _) = ran(&remove, &Harness::default(), None, &[]);
    assert!(said.unwrap().contains("has no key"));
}
