//! The question to the person at the machine shows the gate's longest
//! reason whole, whatever risk words are in force and whatever the screen
//! holds.

use super::Config;
use super::built_in_tests::named;
use super::floor::confirm_chars_least;
use super::floor_tests::refused;
use crate::actions::{StateVerb, parse_line};
use crate::safety::{Decision, check};

/// What a `confirm_chars` below `least` is refused with.
fn too_short(chars: usize, least: usize, example: usize) -> String {
    format!(
        "safety.confirm_chars is {chars}, too few characters for the question to show the \
         command and the reason it is asked, and no setting switches off the rule that sending, \
         deleting and paying wait for a yes from the person at the machine; give {least} or \
         more, the length of the longest reason with the longest risk word in it, as in \
         confirm_chars = {example}"
    )
}

#[test]
fn a_question_too_short_for_its_reason_is_refused() {
    for chars in [1, 80, 220] {
        assert_eq!(
            refused(&format!("[safety]\nconfirm_chars = {chars}")),
            too_short(chars, 221, 300)
        );
    }
    assert!(Config::from_toml("[safety]\nconfirm_chars = 221").is_ok());
}

#[test]
fn a_longer_risk_word_asks_for_a_longer_question() {
    // A reason names its risk word, and a drag's names one at each end: 18
    // characters where the longest built-in word has 11 make it 14 longer.
    let phrase = "[safety]\nrisk_words = [\"Permanently delete\"]";
    assert!(
        Config::from_toml(phrase).is_ok(),
        "the default 300 holds it"
    );
    let with = |chars: usize| format!("{phrase}\nconfirm_chars = {chars}");
    assert_eq!(refused(&with(234)), too_short(234, 235, 300));
    assert!(Config::from_toml(&with(235)).is_ok());
    // A word so long that the default question no longer holds its reason.
    let long = format!("[safety]\nrisk_words = [\"{}\"]", "w".repeat(60));
    assert_eq!(refused(&long), too_short(300, 319, 319));
    assert!(Config::from_toml(&format!("{long}\nconfirm_chars = 319")).is_ok());
    // A word is as long as its characters, not its bytes: twelve Cyrillic
    // letters are one more than the longest built-in word, in 24 bytes.
    let cyrillic = |chars: usize| {
        format!("[safety]\nrisk_words = [\"удалитьнавек\"]\nconfirm_chars = {chars}")
    };
    assert_eq!(refused(&cyrillic(222)), too_short(222, 223, 300));
    assert!(Config::from_toml(&cyrillic(223)).is_ok());
    // A shorter word than the built-in ones changes nothing.
    assert!(Config::from_toml("[safety]\nrisk_words = [\"x\"]\nconfirm_chars = 221").is_ok());
}

/// The longest command and the longest reason the gate of `config` words,
/// in characters, where `word` is its longest risk word. Text the caller
/// writes itself (what a `type`, `open` or `confirm` line holds, a `key`
/// line of many presses) has no longest form and is cut at the setting. A
/// name from the screen is as long as the gate repeats it: printable ones,
/// and ones of characters the gate writes as escapes, a quotation mark and
/// a backslash among them.
fn longest_question_texts(config: &Config, word: &str) -> (usize, usize) {
    let longest_key = "ctrl+shift+alt+meta+backspace";
    let mut config = config.clone();
    config.safety.risk_keys.push(longest_key.to_owned());
    let rules = config.risk_rules().unwrap();
    let names = [
        named(&format!("{word} {}", "x".repeat(200)), false),
        named(&format!("{} {word}", "\u{202e}".repeat(200)), false),
        named(&format!("{} {word}", "\u{200b}".repeat(200)), false),
        named(
            &format!("{}\u{7}{} {word}", "x".repeat(57), "x".repeat(200)),
            false,
        ),
        named(&format!("{word} {}", "\"".repeat(200)), false),
        named(&format!("{word} {}", "\\".repeat(200)), false),
        named(&"y".repeat(200), false),
        named(&"\u{7}".repeat(200), false),
    ];
    let secret = named(&"z".repeat(200), true);
    let (far, point) = (u32::MAX, format!("{},{}", u32::MAX, u32::MAX));
    // Each end of a press or a drag: a point nothing is known of, and an
    // element of each name.
    let mut ends = vec![(point.clone(), None)];
    ends.extend(names.iter().map(|name| (format!("#{far}"), Some(name))));
    let mut lines = vec![
        (format!("key {longest_key}*65535"), None, None),
        ("type \"a b\"".to_owned(), Some(&secret), None),
        (format!("set #{far} \"a\""), Some(&secret), None),
        (format!("scroll {point} right {far}"), None, None),
        (format!("move {point}"), None, None),
        (format!("focus #{far}"), None, None),
        (format!("wait {far}"), None, None),
        (format!("window move {0},{0}", i32::MIN), None, None),
    ];
    for (from, start) in &ends {
        for verb in StateVerb::ALL {
            lines.push((format!("{} #{far}", verb.word()), *start, None));
        }
        // A key, and typed text, that press the element the keyboard is on.
        for line in ["key enter", "key space", "type \"a b\""] {
            lines.push((line.to_owned(), *start, None));
        }
        let click = format!("click {from} double middle ctrl+shift+alt+meta");
        lines.push((click, *start, None));
        for (to, end) in &ends {
            lines.push((format!("drag {from} {to}"), *start, *end));
        }
    }
    let (mut command, mut reason) = (0, 0);
    for (line, element, end) in &lines {
        let parsed = parse_line(line).unwrap();
        // `type` and `set` hold the caller's text.
        if !line.starts_with("type") && !line.starts_with("set") {
            command = command.max(parsed.to_string().chars().count());
        }
        if let Decision::Confirm(why) = check(&parsed, *element, *end, &rules) {
            reason = reason.max(why.chars().count());
        }
    }
    (command, reason)
}

#[test]
fn the_floor_of_the_question_holds_the_longest_reason() {
    let long = "w".repeat(60);
    for (file, word) in [
        (String::new(), "place order"),
        (
            "[safety]\nrisk_words = [\"permanently delete\"]".to_owned(),
            "permanently delete",
        ),
        (
            format!("[safety]\nrisk_words = [\"{long}\"]\nconfirm_chars = 400"),
            long.as_str(),
        ),
    ] {
        let config = Config::from_toml(&file).expect("a valid config");
        let floor = confirm_chars_least(&config.risk_rules().unwrap());
        let (command, reason) = longest_question_texts(&config, word);
        assert!(command > 0 && reason > command, "nothing was measured");
        assert!(
            floor >= reason,
            "with the risk word `{word}` the gate words a reason of {reason} characters and the \
             floor of safety.confirm_chars is {floor}: raise REASON_CHARS in config/floor.rs by \
             the difference, so a question at the floor still shows it whole"
        );
        assert!(config.safety.confirm_chars >= floor);
    }
}
