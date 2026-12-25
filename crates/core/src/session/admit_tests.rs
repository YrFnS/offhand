//! The checks hold in every mode, dry-run included.

use super::fixtures::{MODES, fake, fake_with, run, stop_code, tree, tree_focused_on, tree_with};
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::{Answer, RawElement};

/// Runs `lines` on `tree` in every mode and expects each run to stop at
/// its first line with `code`, having asked the platform to do nothing.
fn stops_everywhere(tree: &RawElement, lines: &str, code: ErrorCode) {
    for mode in MODES {
        let mut fake = fake_with(tree.clone());
        let result = run(mode, &mut fake, lines);
        assert_eq!(stop_code(&result), Some(code), "{mode:?}: {lines}");
        assert_eq!(result.done, 0, "{mode:?}: {lines}");
        assert!(fake.received().is_empty(), "{mode:?}: {lines}");
    }
}

fn stops(lines: &str, code: ErrorCode) {
    stops_everywhere(&tree(), lines, code);
}

/// The same for a risky line that only real input does: it waits for the
/// person, and in background mode, which never runs it, for nobody.
fn stops_for_real_input(tree: &RawElement, lines: &str) {
    for mode in MODES {
        let mut fake = fake_with(tree.clone());
        let result = run(mode, &mut fake, lines);
        let (code, asked) = match mode {
            Mode::DryRun | Mode::Guide => (ErrorCode::NeedsConfirm, 0),
            Mode::Background => (ErrorCode::NeedsDrive, 0),
            Mode::Auto | Mode::Drive => (ErrorCode::NeedsConfirm, 1),
        };
        assert_eq!(stop_code(&result), Some(code), "{mode:?}: {lines}");
        assert_eq!(fake.asked().len(), asked, "{mode:?}: {lines}");
        assert!(fake.received().is_empty(), "{mode:?}: {lines}");
    }
}

/// The gate sits on the one path to the platform: a click on a button
/// named with a risk word reaches no platform call.
fn a_risky_click_reaches_no_platform_call(mode: Mode) {
    let mut fake = fake();
    let result = run(mode, &mut fake, "click #3\nclick #2");

    let stop = result.stopped.unwrap();
    assert_eq!(stop.error.code, ErrorCode::NeedsConfirm);
    assert!(
        stop.error.message.contains("send"),
        "{}",
        stop.error.message
    );
    assert_eq!((result.done, result.dropped), (0, 1));
    assert!(fake.received().is_empty());
}

#[test]
fn the_gate_stops_a_risky_click_in_dry_run() {
    a_risky_click_reaches_no_platform_call(Mode::DryRun);
}

#[test]
fn the_gate_stops_a_risky_click_in_background() {
    a_risky_click_reaches_no_platform_call(Mode::Background);
}

#[test]
fn the_gate_stops_a_risky_click_in_drive() {
    a_risky_click_reaches_no_platform_call(Mode::Drive);
}

#[test]
fn a_harmless_click_passes_the_checks_in_every_mode() {
    for mode in MODES {
        let result = run(mode, &mut fake(), "click #2");
        assert_eq!((result.done, result.stopped), (1, None), "{mode:?}");
    }
}

#[test]
fn an_element_the_snapshot_lacks_is_an_invalid_command() {
    for line in ["click #99", "click #0", "drag #2 #99", "focus #99"] {
        stops(line, ErrorCode::InvalidCommand);
    }
}

#[test]
fn key_and_type_are_judged_on_the_focused_element() {
    let on_send = tree_focused_on("Send");
    stops_for_real_input(&on_send, "key enter");
    stops_for_real_input(&on_send, r#"type "a b""#);

    let in_password = tree_focused_on("Password");
    stops_for_real_input(&in_password, r#"type "hunter2""#);

    let on_save = tree_focused_on("Save draft");
    let result = run(Mode::Drive, &mut fake_with(on_save), "key enter");
    assert_eq!(result.stopped, None);
}

#[test]
fn a_risk_shortcut_and_a_password_field_need_approval() {
    stops_for_real_input(&tree(), "key alt+f4");
    stops(r#"set #8 "hunter2""#, ErrorCode::NeedsConfirm);
}

#[test]
fn a_key_that_makes_a_character_into_a_password_field_needs_approval() {
    let in_password = tree_focused_on("Password");
    for line in ["key a", "key shift+a", "key 1*3"] {
        stops_for_real_input(&in_password, line);
    }
    // A named key and a chord with Ctrl are judged as before.
    for line in ["key enter", "key tab", "key backspace", "key ctrl+a"] {
        let result = run(Mode::Drive, &mut fake_with(in_password.clone()), line);
        assert_eq!(result.stopped, None, "{line}");
    }
    let result = run(Mode::Drive, &mut fake(), "key a");
    assert_eq!(result.stopped, None);
}

#[test]
fn confirm_ends_in_needs_confirm_without_a_yes() {
    // Nobody answers a fake with no answer scripted, in any mode.
    stops(r#"confirm "Archive the thread?""#, ErrorCode::NeedsConfirm);

    let mut fake = fake();
    fake.answer(Answer::No);
    let result = run(Mode::Drive, &mut fake, r#"confirm "Archive the thread?""#);
    assert_eq!(
        result.stopped.unwrap().error.message,
        "The person at the machine said no. The line was stopped for: Archive the thread?. Tell the person, and do not try to reach the same end another way."
    );

    let result = run(Mode::DryRun, &mut fake, r#"confirm "Archive the thread?""#);
    assert_eq!(result.stopped.unwrap().error.message, "Archive the thread?");
}

#[test]
fn a_disabled_element_is_refused() {
    for line in ["click #5", "drag #2 #5", "move #5", "scroll #5 down"] {
        stops(line, ErrorCode::Refused);
    }
}

#[test]
fn the_checks_run_in_their_order() {
    // An unknown element comes before a disabled one.
    stops("drag #5 #99", ErrorCode::InvalidCommand);
    // The gate comes before the disabled check.
    let disabled_send = tree_with("Send", |send| send.state.enabled = false);
    stops_everywhere(&disabled_send, "click #3", ErrorCode::NeedsConfirm);
    // The gate comes before what `open` makes of the text.
    stops_for_real_input(&tree(), r#"open "notes.txt""#);
}

#[test]
fn a_drag_is_judged_where_it_ends_too() {
    // #3 is "Send": what is dragged from #2 is let go on it.
    stops_for_real_input(&tree(), "drag #2 #3");
    let mut fake = fake();
    fake.answer(Answer::Yes);
    let result = run(Mode::Drive, &mut fake, "drag #2 #3");
    assert_eq!(result.stopped, None);
    assert_eq!(fake.received().len(), 4);
    let (question, _) = &fake.asked()[0];
    let shown = "Command: drag #2 #3\nElement: button \"Save draft\"\nWhere the drag ends: button \
                 \"Send\"\nReason: \"Save draft\" matches no risk word; where the drag ends, \
                 \"Send\" matches the risk word `send`";
    assert!(question.ends_with(shown), "{question}");
}

#[test]
fn set_and_focus_need_the_capability() {
    // A button holds no value, and plain text takes no focus.
    stops(r#"set #2 "Sam""#, ErrorCode::Unsupported);
    stops("focus #7", ErrorCode::Unsupported);
}
