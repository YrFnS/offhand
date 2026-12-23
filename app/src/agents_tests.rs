use super::*;

/// The contract of `offhand agents --json`.
const TWO: &str = r#"{"agents":[
    {"number":2,"id":"1f","process":1234,"client":"claude-code","mode":"background","desktop":"own",
     "window":{"app":"charmap","title":"Character Map"},"state":"working","started":1797980179},
    {"number":3,"id":"2e","process":99,"client":"codex","mode":"drive","desktop":"person",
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
fn an_agent_is_known_by_its_number_and_id_alone() {
    let known = &serde_json::from_str::<Agents>(TWO).unwrap().agents[0];
    // Nothing of it can be read, and it is the same session.
    let silent = r#"{"number":2,"id":"1f","process":null,"client":null,"mode":null,
        "desktop":null,"window":null,"state":null,"started":null}"#;
    let silent = serde_json::from_str::<Agent>(silent).unwrap();
    assert!(silent.is("2", known.id()) && known.is("2", silent.id()));
    // A later agent with the number, and another number.
    assert!(!known.is("2", "3a") && !known.is("3", "1f"));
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
