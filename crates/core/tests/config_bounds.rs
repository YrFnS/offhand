//! Settings refused with a value offhand cannot work with: the message names
//! the setting and a value that does.

use offhand_core::config::Config;
use offhand_core::error::ErrorCode;

fn refused(text: &str) -> String {
    let error = Config::from_toml(text).expect_err(text);
    assert_eq!(error.code, ErrorCode::InvalidConfig, "{text}");
    error.message
}

#[test]
fn a_request_has_the_time_ui_automation_starts_with() {
    // With one read for a web page, which has no pause to fit in.
    let request = |millis: u32| format!("limits.request_millis = {millis}\nweb.page_reads = 1");
    for millis in [0, 1, 20, 49] {
        let said = "limits.request_millis must be at least 50";
        assert_eq!(refused(&request(millis)), said, "{millis}");
    }
    let config = Config::from_toml(&request(50)).expect("the least");
    assert_eq!(config.limits.request_millis, 50);
}

#[test]
fn the_question_to_the_person_has_a_longest_form() {
    let chars = |chars: usize| format!("[safety]\nconfirm_chars = {chars}");
    assert!(Config::from_toml(&chars(600)).is_ok());
    for many in [601, 1_000_000] {
        assert_eq!(
            refused(&chars(many)),
            format!(
                "safety.confirm_chars is {many}, so many characters that the question may not fit \
                 on a screen, and no setting switches off the rule that sending, deleting and \
                 paying wait for a yes from the person at the machine; give 600 or less, as in \
                 confirm_chars = 300"
            )
        );
    }
    // A risk word whose reason would need a longer question than that.
    let word = |letters: usize| {
        let word = "w".repeat(letters);
        format!("[safety]\nconfirm_chars = 600\nrisk_words = [\"{word}\"]")
    };
    assert!(Config::from_toml(&word(200)).is_ok());
    assert_eq!(
        refused(&word(201)),
        "safety.risk_words names a word or phrase of 201 characters, and the question to the \
         person has room for 200; write a shorter one"
    );
}

#[test]
fn a_file_sets_how_long_a_post_may_take_to_reach_the_watch() {
    let seen = |millis: u32| format!("[drive]\nseen_millis = {millis}");
    for millis in [50, 1000, 5000] {
        let config = Config::from_toml(&seen(millis)).expect("in bounds");
        assert_eq!(config.drive.seen_millis, millis);
    }
    for millis in [0, 49, 5001] {
        let said = "drive.seen_millis must be at least 50 and at most 5000";
        assert_eq!(refused(&seen(millis)), said, "{millis}");
    }
}

#[test]
fn a_file_sets_how_long_a_pressed_button_stays_down() {
    let down = |millis: u32| format!("[drive]\nbutton_down_millis = {millis}");
    for millis in [0, 30, 100] {
        let config = Config::from_toml(&down(millis)).expect("in bounds");
        assert_eq!(config.drive.button_down_millis, millis);
    }
    let said = "drive.button_down_millis must be at most 100";
    assert_eq!(refused(&down(101)), said);
}
