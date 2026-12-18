//! No value in a config file turns a rule under Safety off; one that tunes
//! a rule still loads.

use super::Config;
use super::floor::CONFIRM_CHARS_LEAST;
use crate::actions::{StateVerb, parse_line};
use crate::error::ErrorCode;
use crate::perception::{Capabilities, Element, Role, State};
use crate::safety::{Decision, check};

/// The message `text` is refused with. It must be refused as a bad config.
fn refused(text: &str) -> String {
    let error = Config::from_toml(text).expect_err("the value turns a safety rule off");
    assert_eq!(error.code, ErrorCode::InvalidConfig, "{text}");
    error.message
}

#[test]
fn a_list_of_risk_words_that_names_none_is_refused() {
    // Empty, and empty once the entries with no word in them are dropped:
    // a blank, punctuation, a character that takes no space.
    for list in ["[]", "[\"\"]", "[\" \", \"?!\", \"\\u200b\"]"] {
        assert_eq!(
            refused(&format!("[safety]\nrisk_words = {list}")),
            "safety.risk_words names no word, and no setting switches off the rule that \
             sending, deleting and paying wait for a yes from the person at the machine; name \
             at least one word or phrase, as in risk_words = [\"send\", \"delete\"], or leave \
             the key out for the defaults",
            "{list}"
        );
    }
}

#[test]
fn a_list_of_risk_keys_that_names_none_is_refused() {
    assert_eq!(
        refused("[safety]\nrisk_keys = []"),
        "safety.risk_keys names no shortcut, and no setting switches off the rule that \
         sending, deleting and paying wait for a yes from the person at the machine; name at \
         least one shortcut, as in risk_keys = [\"alt+f4\", \"ctrl+enter\"], or leave the key \
         out for the defaults"
    );
}

#[test]
fn a_settle_time_that_outlasts_a_second_is_refused() {
    for millis in [1001, u32::MAX] {
        assert_eq!(
            refused(&format!("[safety]\nstop_settle_millis = {millis}")),
            format!(
                "safety.stop_settle_millis is {millis}, and no setting switches off the rule \
                 that the stop key stops everything; give 1000 or less, as in \
                 stop_settle_millis = 100"
            )
        );
    }
    assert!(Config::from_toml("[safety]\nstop_settle_millis = 1000").is_ok());
}

#[test]
fn a_pace_that_outlasts_a_second_is_refused() {
    for millis in [1001, u32::MAX] {
        assert_eq!(
            refused(&format!("[safety]\nstop_pace_millis = {millis}")),
            format!(
                "safety.stop_pace_millis is {millis}, and no setting switches off the rule \
                 that the stop key stops everything; give 1000 or less, as in \
                 stop_pace_millis = 30"
            )
        );
    }
    assert!(Config::from_toml("[safety]\nstop_pace_millis = 1000").is_ok());
}

#[test]
fn a_question_too_short_for_its_reason_is_refused() {
    for chars in [1, 80, 220] {
        assert_eq!(
            refused(&format!("[safety]\nconfirm_chars = {chars}")),
            format!(
                "safety.confirm_chars is {chars}, too few characters for the question to show \
                 the command and the reason it is asked, and no setting switches off the rule \
                 that sending, deleting and paying wait for a yes from the person at the \
                 machine; give 221 or more, as in confirm_chars = 300"
            )
        );
    }
    assert!(Config::from_toml("[safety]\nconfirm_chars = 221").is_ok());
}

/// The longest command and the longest reason the gate words today, in
/// characters. Text the caller writes itself (what a `type`, `open` or
/// `confirm` line holds, a `key` line of many presses) has no longest form
/// and is cut at the setting; a label from the screen is as long as the
/// gate repeats it, and the risk word is the longest of the defaults.
fn longest_question_texts() -> (usize, usize) {
    let longest_key = "ctrl+shift+alt+meta+backspace";
    let config = Config::from_toml(&format!("[safety]\nrisk_keys = [\"{longest_key}\"]"));
    let config = config.expect("a tuned config");
    let rules = config.risk_rules().unwrap();
    let word = config.safety.risk_words.iter();
    let word = word.max_by_key(|word| word.chars().count()).unwrap();
    let named = |name: String, password: bool| Element {
        id: 1,
        depth: 0,
        role: Role::Button,
        name,
        value: None,
        state: State {
            password,
            ..State::default()
        },
        bounds: None,
        capabilities: Capabilities::default(),
    };
    let risky = named(format!("{word} {}", "x".repeat(200)), false);
    let harmless = named("y".repeat(200), false);
    let secret = named("z".repeat(200), true);
    let (far, point) = (u32::MAX, format!("{},{}", u32::MAX, u32::MAX));
    // Each end of a press or a drag: a point nothing is known of, an
    // element with a risk word in its name, and one with none.
    let ends = [
        (point.clone(), None),
        (format!("#{far}"), Some(&risky)),
        (format!("#{far}"), Some(&harmless)),
    ];
    let mut lines = vec![
        (format!("key {longest_key}*65535"), None, None),
        ("type \"a b\"".to_owned(), Some(&secret), None),
        (format!("set #{far} \"a\""), Some(&secret), None),
        (format!("scroll {point} right {far}"), None, None),
        (format!("move {point}"), None, None),
        (format!("focus #{far}"), None, None),
        (format!("wait {far}"), None, None),
    ];
    for verb in StateVerb::ALL {
        lines.push((format!("{} #{far}", verb.word()), Some(&risky), None));
    }
    for (from, start) in &ends {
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
    let (command, reason) = longest_question_texts();
    assert!(command > 0 && reason > command, "nothing was measured");
    let longest = command.max(reason);
    assert!(
        CONFIRM_CHARS_LEAST >= longest,
        "the gate now words a text of {longest} characters: raise CONFIRM_CHARS_LEAST in \
         config/floor.rs to it, so a question at the floor still shows it whole"
    );
    assert!(Config::default().safety.confirm_chars >= CONFIRM_CHARS_LEAST);
}

#[test]
fn a_one_letter_address_scheme_is_refused() {
    // As written, with its colon, and beside schemes that are allowed.
    for (list, letter) in [
        ("[\"c\"]", 'c'),
        ("[\"C:\"]", 'c'),
        ("[\"https\", \"d:/\"]", 'd'),
    ] {
        assert_eq!(
            refused(&format!("[safety]\nopen_schemes = {list}")),
            format!(
                "safety.open_schemes names `{letter}`, a one-letter name that is a drive \
                 letter on Windows, so a path on that drive would open unasked, and no setting \
                 switches off the rule that `open` asks before it opens a path; name schemes of \
                 two letters or more, as in open_schemes = [\"http\", \"https\"]"
            ),
            "{list}"
        );
    }
    let longer = "[safety]\nopen_schemes = [\"mailto\", \"ms-settings\", \"h2\"]";
    assert!(Config::from_toml(longer).is_ok());
}

/// Loads a config whose only address scheme is `entry`, written as TOML
/// writes a string, and holds its refusal to name it as `shown`.
fn is_no_scheme(entry: &str, shown: &str) {
    assert_eq!(
        refused(&format!("[safety]\nopen_schemes = [\"https\", {entry}]")),
        format!(
            "safety.open_schemes names `{shown}`, which is not a scheme, so text that is a path \
             could pass for an address and open unasked, and no setting switches off the rule \
             that `open` asks before it opens a path; a scheme is a letter followed by letters, \
             digits, `+`, `-` or `.`, as in open_schemes = [\"http\", \"https\"]"
        )
    );
}

#[test]
fn a_scheme_that_is_the_start_of_a_whole_path_is_refused() {
    is_no_scheme(r"'\\?\C'", r"\\?\c");
}

#[test]
fn a_scheme_that_is_the_start_of_a_device_path_is_refused() {
    is_no_scheme(r"'\\.\C'", r"\\.\c");
}

#[test]
fn a_scheme_with_a_slash_in_it_is_refused() {
    is_no_scheme("'https://example.com'", "https://example.com");
}

#[test]
fn a_scheme_with_a_backslash_in_it_is_refused() {
    is_no_scheme(r"'docs\notes'", r"docs\notes");
}

#[test]
fn a_scheme_with_a_colon_in_it_is_refused() {
    is_no_scheme("'ms:settings'", "ms:settings");
}

#[test]
fn a_scheme_with_a_space_in_it_is_refused() {
    is_no_scheme("'my app'", "my app");
}

#[test]
fn a_scheme_that_starts_with_no_letter_is_refused() {
    is_no_scheme("'1password'", "1password");
    is_no_scheme("'+x'", "+x");
}

#[test]
fn schemes_and_no_scheme_at_all_load() {
    let schemes = |list: &str| Config::from_toml(&format!("[safety]\nopen_schemes = {list}"));
    assert!(schemes("[]").is_ok());
    assert!(schemes("[\"HTTPS://\", \"mailto:\", \"ms-settings\", \"x.y+z\", \"h2\"]").is_ok());
}

#[test]
fn a_pace_shorter_than_two_looks_of_the_watch_is_refused() {
    for millis in [1, 19] {
        assert_eq!(
            refused(&format!("[safety]\nstop_pace_millis = {millis}")),
            format!(
                "safety.stop_pace_millis is {millis}, and no setting switches off the rule \
                 that the stop key stops everything; give 20 or more, as in \
                 stop_pace_millis = 30"
            )
        );
    }
    assert!(Config::from_toml("[safety]\nstop_pace_millis = 20").is_ok());
}

#[test]
fn presses_of_the_stop_key_faster_than_a_hand_are_refused() {
    let timing = |presses: u32, millis: u32| {
        format!("[safety]\nstop_presses = {presses}\nstop_millis = {millis}")
    };
    for (presses, millis, least) in [
        (2, 1, 200),
        (2, 199, 200),
        (3, 399, 400),
        (255, 600, 50_800),
    ] {
        assert_eq!(
            refused(&timing(presses, millis)),
            format!(
                "safety.stop_millis leaves {millis} ms for {presses} presses of the stop key, \
                 faster than a hand presses, and no setting switches off the rule that the stop \
                 key stops everything; give at least {least}, which is 200 for each press after \
                 the first, or ask for fewer presses in safety.stop_presses"
            )
        );
        assert!(Config::from_toml(&timing(presses, least)).is_ok());
    }
    // One press stops at once, however short the time.
    assert!(Config::from_toml(&timing(1, 1)).is_ok());
}

#[test]
fn the_defaults_load() {
    assert_eq!(Config::from_toml(""), Ok(Config::default()));
}

#[test]
fn a_file_that_tunes_the_safety_rules_loads() {
    // Other words, one shortcut, no address that opens unasked, another
    // stop key pressed more often, and other waits.
    let text = "[safety]\nrisk_words = [\"حذف\", \"  \"]\nrisk_keys = [\"ctrl+s\"]\n\
                open_schemes = []\nconfirm_millis = 2000\nstop_key = \"f12\"\n\
                stop_presses = 3\nstop_millis = 900\nstop_settle_millis = 250\n\
                stop_pace_millis = 45\n";
    let safety = Config::from_toml(text).expect("a tuned config").safety;
    assert_eq!(safety.risk_words, ["حذف", "  "]);
    assert_eq!(safety.risk_keys, ["ctrl+s"]);
    assert!(safety.open_schemes.is_empty());
    assert_eq!((safety.stop_key.as_str(), safety.stop_presses), ("f12", 3));
    assert_eq!(
        (safety.stop_settle_millis, safety.stop_pace_millis),
        (250, 45)
    );
}
