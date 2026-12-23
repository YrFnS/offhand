use super::*;

/// The contract of `offhand agents --json`.
const TWO: &str = r#"{"agents":[
    {"number":2,"process":1234,"client":"claude-code","mode":"background","desktop":"own",
     "window":{"app":"charmap","title":"Character Map"},"state":"working","started":1797980179},
    {"number":3,"process":99,"client":"codex","mode":"drive","desktop":"person",
     "window":null,"state":"paused","started":1797989025}]}"#;

#[test]
fn reads_the_contract() {
    let agents = serde_json::from_str::<Agents>(TWO).unwrap().agents;
    let [one, other] = agents.as_slice() else {
        panic!("two agents: {agents:?}");
    };
    assert_eq!(
        (one.number, one.client.as_deref()),
        (2, Some("claude-code"))
    );
    assert_eq!(
        (one.desktop, one.state),
        (Some(Desktop::Own), Some(State::Working))
    );
    let window = one.window.as_ref().unwrap();
    assert_eq!(
        (window.app.as_str(), window.title.as_str()),
        ("charmap", "Character Map")
    );
    assert_eq!(
        (other.desktop, other.state),
        (Some(Desktop::Person), Some(State::Paused))
    );
    assert_eq!(other.window, None);
    assert_eq!(one.started, Some(1_797_980_179));
}

#[test]
fn an_agent_that_cannot_be_read_may_be_the_one_of_its_number() {
    let silent = r#"{"number":2,"process":null,"client":null,"mode":null,"desktop":null,
        "window":null,"state":null,"started":null}"#;
    let silent = serde_json::from_str::<Agent>(silent).unwrap();
    let known = &serde_json::from_str::<Agents>(TWO).unwrap().agents[0];
    assert!(silent.is("2", &known.id()) && known.is("2", &silent.id()));
    assert!(silent.is("2", &silent.id()) && known.is("2", &known.id()));
    assert!(!silent.is("3", "3/99/1797989025") && !known.is("2", "2/1/1"));
}

#[test]
fn an_agent_that_took_a_number_over_is_another_one() {
    let agents = serde_json::from_str::<Agents>(TWO).unwrap().agents;
    let one = &agents[0];
    let process = Agent {
        process: Some(1235),
        ..one.clone()
    };
    let started = Agent {
        started: one.started.map(|since| since + 1),
        ..one.clone()
    };
    let busy = Agent {
        state: Some(State::Ready),
        window: None,
        ..one.clone()
    };
    assert_ne!(one.id(), process.id());
    assert_ne!(one.id(), started.id());
    assert_eq!(one.id(), busy.id());
}

#[test]
fn text_from_outside_is_one_plain_bounded_line() {
    let plain = |said: &str| plain(said, 20);
    assert_eq!(plain(" a\r\nb\tc "), "a  b c");
    // A right-to-left override, an escape and a zero-width space.
    assert_eq!(plain("a\u{202e}b\u{1b}c\u{200b}d"), "abcd");
    assert_eq!(plain("<b>&amp;</b>"), "<b>&amp;</b>");
    assert_eq!(plain("خريطة"), "خريطة");
    let long = plain(&"x".repeat(5000));
    assert_eq!(long.chars().count(), 21);
    assert!(long.ends_with('…'));
}
