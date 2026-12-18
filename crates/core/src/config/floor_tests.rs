//! No value in a config file turns a rule under Safety off; one that tunes
//! a rule still loads.

use super::Config;
use crate::error::ErrorCode;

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
