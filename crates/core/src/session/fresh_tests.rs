//! A line that names elements is judged, and acts, on what those elements
//! are when it runs, not on what the snapshot said they were.

use super::fixtures::{
    MODES, batch, fail_after_the_stop_key, fake, handle, run_after_change, session, stop_code,
    tree, tree_with,
};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Bounds, Role};
use crate::platform::fake::Received;
use crate::platform::{ElementAction, InputEvent, RawElement};

/// Runs `lines` in every mode on a screen that became `now` after the
/// snapshot, and expects each run to stop at its first line with `code`,
/// having asked the platform to do nothing. Returns the last message.
fn stops_everywhere(now: &RawElement, lines: &str, code: ErrorCode) -> String {
    let mut message = String::new();
    for mode in MODES {
        let (result, fake) = run_after_change(mode, now.clone(), lines);
        assert_eq!(result.done, 0, "{mode:?}: {lines}");
        let error = result.stopped.expect("the line stops").error;
        assert_eq!(error.code, code, "{mode:?}: {lines}");
        assert!(fake.received().is_empty(), "{mode:?}: {lines}");
        message = error.message;
    }
    message
}

/// Expects `lines` to run to the end in every mode on a screen that became
/// `now` after the snapshot.
fn runs_everywhere(now: &RawElement, lines: &str) {
    for mode in MODES {
        let (result, _) = run_after_change(mode, now.clone(), lines);
        assert_eq!(result.stopped, None, "{mode:?}: {lines}");
    }
}

#[test]
fn an_element_with_a_new_name_or_role_is_a_stale_ref() {
    let renamed = tree_with("Save draft", |save| save.name = "Save".to_owned());
    let another_role = tree_with("Save draft", |save| save.role = Role::Link);
    for now in [&renamed, &another_role] {
        for line in ["click #2", "move #2", "drag #6 #2", "scroll #2 down"] {
            let message = stops_everywhere(now, line, ErrorCode::StaleRef);
            assert!(message.contains("#2"), "{message}");
            assert!(message.contains("observe again"), "{message}");
        }
    }
    // The other elements are what they were.
    runs_everywhere(&renamed, "focus #4\nset #4 \"Sam\"");
}

#[test]
fn a_label_that_became_a_risk_word_stops_the_click() {
    // The ref no longer names what the caller saw, so it is stale: nobody
    // is asked to approve a click the caller did not mean.
    let now = tree_with("Save draft", |save| save.name = "Send".to_owned());
    stops_everywhere(&now, "click #2", ErrorCode::StaleRef);
}

#[test]
fn an_element_that_is_gone_is_a_stale_ref() {
    let mut now = tree();
    now.children.retain(|child| child.name != "Save draft");
    for line in ["click #2", "drag #6 #2"] {
        let message = stops_everywhere(&now, line, ErrorCode::StaleRef);
        assert_eq!(message, "#2 is gone; observe again");
    }
}

#[test]
fn the_disabled_check_judges_the_element_as_it_is_now() {
    let disabled = tree_with("Save draft", |save| save.state.enabled = false);
    for line in ["click #2", "drag #6 #2"] {
        let message = stops_everywhere(&disabled, line, ErrorCode::Refused);
        assert_eq!(message, "#2 is disabled");
    }

    // #5 was disabled in the snapshot and is not any more.
    let enabled = tree_with("Archive", |archive| archive.state.enabled = true);
    runs_everywhere(&enabled, "click #5");
}

#[test]
fn the_gate_judges_the_element_as_it_is_now() {
    // "To" turned into a password field after the snapshot.
    let now = tree_with("To", |to| to.state.password = true);
    stops_everywhere(&now, r#"set #4 "hunter2""#, ErrorCode::NeedsConfirm);

    // #8 shows its password since the snapshot: it is one by its name.
    let now = tree_with("Password", |field| field.state.password = false);
    stops_everywhere(&now, r#"set #8 "Sam""#, ErrorCode::NeedsConfirm);
}

#[test]
fn what_an_element_can_do_is_read_again() {
    let now = tree_with("Save draft", |save| save.capabilities.press = false);
    let (result, fake) = run_after_change(Mode::Background, now, "click #2");
    assert_eq!(stop_code(&result), Some(ErrorCode::NeedsDrive));
    assert!(fake.received().is_empty());

    let now = tree_with("To", |to| to.capabilities.set_value = false);
    stops_everywhere(&now, r#"set #4 "Sam""#, ErrorCode::Unsupported);
}

#[test]
fn a_drive_click_lands_where_the_element_is_now() {
    let moved = tree_with("Save draft", |save| {
        save.bounds = Some(Bounds {
            x: 500,
            y: 400,
            width: 80,
            height: 20,
        });
    });
    let (result, fake) = run_after_change(Mode::Drive, moved, "click #2");
    assert_eq!(result.stopped, None);
    let pointer = InputEvent::PointerMove { x: 540, y: 410 };
    assert_eq!(fake.received().first(), Some(&Received::Input(pointer)));

    let off_screen = tree_with("Save draft", |save| save.bounds = None);
    let (result, fake) = run_after_change(Mode::Drive, off_screen, "click #2");
    assert_eq!(stop_code(&result), Some(ErrorCode::Refused));
    assert!(fake.received().is_empty());
}

#[test]
fn a_screen_that_did_not_change_runs_in_every_mode() {
    runs_everywhere(&tree(), "click #2\nscroll #6 down\nfocus #4");

    let (result, fake) = run_after_change(Mode::Background, tree(), "click #2");
    assert_eq!(result.done, 1);
    let press = Received::Action(handle(2), ElementAction::Press);
    assert_eq!(fake.received(), [press]);
}

#[test]
fn a_platform_that_cannot_read_an_element_stops_the_line() {
    for mode in MODES {
        let mut fake = fake();
        let mut session = session(mode);
        let (number, _) = session.observe(&mut fake).unwrap();

        let error = Error::new(ErrorCode::Unsupported, "this OS cannot read one element");
        fail_after_the_stop_key(&mut fake, mode, error.clone());
        let result = session
            .run(&mut fake, number, &batch("click #2\nclick #2"))
            .unwrap();
        assert_eq!(result.stopped.unwrap().error, error, "{mode:?}");
        assert_eq!((result.done, result.dropped), (0, 1), "{mode:?}");
        assert!(fake.received().is_empty(), "{mode:?}");
    }
}
