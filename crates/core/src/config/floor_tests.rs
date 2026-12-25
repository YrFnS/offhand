//! No value in a config file turns a rule under Safety off; one that tunes
//! a rule still loads.

use super::Config;
use crate::error::ErrorCode;

/// The message `text` is refused with. It must be refused as a bad config.
pub(super) fn refused(text: &str) -> String {
    let error = Config::from_toml(text).expect_err("the value turns a safety rule off");
    assert_eq!(error.code, ErrorCode::InvalidConfig, "{text}");
    error.message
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
fn a_scheme_that_starts_with_a_letter_outside_ascii_is_refused() {
    is_no_scheme("'étoile'", "étoile");
    // One such letter is no drive letter, and no scheme either.
    is_no_scheme("'É'", "é");
}

#[test]
fn a_scheme_with_a_letter_or_a_digit_outside_ascii_in_it_is_refused() {
    is_no_scheme("'httpé'", "httpé");
    is_no_scheme("'ab٣'", "ab٣");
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
fn a_grace_in_which_the_person_does_not_pause_a_batch_is_one_second_at_most() {
    let drive = |text: &str| Config::from_toml(&format!("[drive]\n{text}"));
    for millis in [1001, 10_000] {
        assert_eq!(
            refused(&format!("[drive]\npause_grace_millis = {millis}")),
            "drive.pause_grace_millis must be at most 1000"
        );
    }
    assert!(drive("pause_grace_millis = 1000").is_ok());
    // The time a resume listens makes the tool stricter, and keeps its bound.
    assert!(drive("pause_quiet_millis = 10000").is_ok());
}

#[test]
fn a_stop_key_that_not_every_keyboard_has_is_refused() {
    let file = |key: &str| format!("[safety]\nstop_key = '{key}'");
    // The function keys past F12, a letter of one layout, punctuation, and
    // the space bar as a character: every keyboard has it, and the message
    // says how it is written.
    for key in ["f13", "F24", "é", ";", "quote", " "] {
        assert_eq!(
            refused(&file(key)),
            format!(
                "safety.stop_key `{key}` is not one of the keys the stop key may be, and no \
                 setting switches off the rule that the stop key stops everything; name a \
                 letter, a digit, a named key such as esc, tab, space or home, or f1 to f12, \
                 as in stop_key = \"esc\""
            )
        );
    }
    for key in [
        "esc", "q", "Q", "7", "f1", "F12", "tab", "space", "pagedown", "left",
    ] {
        assert!(Config::from_toml(&file(key)).is_ok(), "{key}");
    }
}

#[test]
fn a_risk_word_with_no_letter_and_no_digit_is_refused() {
    // Nothing, a space, punctuation, an emoji, and two characters that
    // take no space, the second of them a letter by its Unicode class.
    for (written, shown) in [
        ("", ""),
        (" ", " "),
        ("?!", "?!"),
        ("🗑", "🗑"),
        ("\u{200b}", r"\u{200b}"),
        ("\u{115f}", r"\u{115f}"),
    ] {
        assert_eq!(
            refused(&format!("[safety]\nrisk_words = ['archive', '{written}']")),
            format!(
                "safety.risk_words names `{shown}`, which holds no letter and no digit and so \
                 matches no name on a screen; write a word or a phrase, as in \
                 risk_words = [\"archive\"]"
            )
        );
    }
    // Punctuation around a word, another script, and a digit alone load.
    assert!(Config::from_toml("[safety]\nrisk_words = ['!archive!', 'حذف', '7']").is_ok());
}

#[test]
fn more_presses_of_the_stop_key_than_five_are_refused() {
    for presses in [6, 255] {
        // With time enough for that many, so only their number is wrong.
        let file = format!("[safety]\nstop_presses = {presses}\nstop_millis = 60000");
        assert_eq!(
            refused(&file),
            format!(
                "safety.stop_presses is {presses}, more presses than a person makes in a \
                 hurry, and no setting switches off the rule that the stop key stops \
                 everything; give 1 to 5, as in stop_presses = 2"
            )
        );
    }
    assert!(Config::from_toml("[safety]\nstop_presses = 5\nstop_millis = 800").is_ok());
}

#[test]
fn presses_of_the_stop_key_faster_than_a_hand_are_refused() {
    let timing = |presses: u32, millis: u32| {
        format!("[safety]\nstop_presses = {presses}\nstop_millis = {millis}")
    };
    for (presses, millis, least) in [(2, 1, 200), (2, 199, 200), (3, 399, 400), (5, 799, 800)] {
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
    let text = "[safety]\nrisk_words = [\"حذف\", \"archive\"]\nrisk_keys = [\"ctrl+s\"]\n\
                open_schemes = []\nconfirm_millis = 2000\nstop_key = \"f12\"\n\
                stop_presses = 3\nstop_millis = 900\nstop_settle_millis = 250\n\
                stop_pace_millis = 45\n";
    let safety = Config::from_toml(text).expect("a tuned config").safety;
    assert_eq!(safety.risk_words, ["حذف", "archive"]);
    assert_eq!(safety.risk_keys, ["ctrl+s"]);
    assert!(safety.open_schemes.is_empty());
    assert_eq!((safety.stop_key.as_str(), safety.stop_presses), ("f12", 3));
    assert_eq!(
        (safety.stop_settle_millis, safety.stop_pace_millis),
        (250, 45)
    );
}

#[test]
fn an_app_has_no_longer_than_five_seconds_for_the_clipboard() {
    let drive = |millis: u32| Config::from_toml(&format!("[drive]\nclipboard_millis = {millis}"));
    assert!(drive(5000).is_ok());
    let error = drive(5001).expect_err("too long");
    assert_eq!(error.message, "drive.clipboard_millis must be at most 5000");
}
