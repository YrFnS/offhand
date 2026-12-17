//! `type` and `key` act on the focused element, so the session knows which
//! element that is or refuses the line.

use super::fixtures::{
    MODES, batch, fake, fake_with, handle, run, session, stop_code, tree_focused_on,
};
use crate::actions::{Key, NamedKey};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{ElementAction, InputEvent, InputKey};

/// The fixture window with keyboard focus on none of its elements.
fn unfocused() -> FakePlatform {
    fake_with(tree_focused_on(""))
}

fn focus_action(id: u64) -> Received {
    Received::Action(handle(id), ElementAction::Focus)
}

fn text(text: &str) -> Received {
    Received::Input(InputEvent::Text(text.to_owned()))
}

#[test]
fn typing_after_focusing_a_password_field_needs_approval() {
    for typed in ["hunter2", "x"] {
        let mut fake = unfocused();
        let lines = format!("focus #8\ntype \"{typed}\"");
        let result = run(Mode::Drive, &mut fake, &lines);

        assert_eq!(result.done, 1);
        let stop = result.stopped.unwrap();
        assert_eq!((stop.line, stop.error.code), (2, ErrorCode::NeedsConfirm));
        assert_eq!(
            fake.received(),
            [focus_action(8)],
            "nothing is posted after the focus action"
        );
    }
}

#[test]
fn typing_before_any_snapshot_is_refused_in_every_mode() {
    for mode in MODES {
        for line in [r#"type "hunter2""#, "key enter"] {
            let mut fake = fake();
            let result = session(mode).run(&mut fake, 0, &batch(line)).unwrap();

            let error = result.stopped.unwrap().error;
            assert_eq!(error.code, ErrorCode::StaleRef, "{mode:?}: {line}");
            // The caller is told both ways out.
            assert!(error.message.contains("`focus`"), "{}", error.message);
            assert!(error.message.contains("observe"), "{}", error.message);
            assert!(fake.received().is_empty(), "{mode:?}: {line}");
        }
    }
}

#[test]
fn a_key_after_a_click_is_refused_in_every_mode() {
    for mode in MODES {
        // The fixture has focus on #4, so only the click stands in the way.
        let mut fake = fake();
        let result = run(mode, &mut fake, "click #2\nkey enter");

        assert_eq!(result.done, 1, "{mode:?}");
        let stop = result.stopped.unwrap();
        assert_eq!(
            (stop.line, stop.error.code),
            (2, ErrorCode::StaleRef),
            "{mode:?}"
        );
        // The click alone: nothing, one press action, or move, down, up.
        let click_only = match mode {
            Mode::DryRun => 0,
            Mode::Background => 1,
            Mode::Drive => 3,
        };
        assert_eq!(fake.received().len(), click_only, "{mode:?}");
    }
}

#[test]
fn what_a_click_did_to_focus_outlasts_its_batch() {
    let mut fake = fake();
    let mut session = session(Mode::Drive);
    let (number, _) = session.observe(&mut fake).unwrap();

    let clicked = session.run(&mut fake, number, &batch("click #2")).unwrap();
    assert_eq!(clicked.stopped, None);
    let typed = session
        .run(&mut fake, number, &batch(r#"type "x""#))
        .unwrap();
    assert_eq!(stop_code(&typed), Some(ErrorCode::StaleRef));
    assert_eq!(fake.received().len(), 3, "the click and nothing after it");

    // A new snapshot says where focus is again.
    let (number, _) = session.observe(&mut fake).unwrap();
    let typed = session
        .run(&mut fake, number, &batch(r#"type "x""#))
        .unwrap();
    assert_eq!(typed.stopped, None);
    assert_eq!(fake.received().last(), Some(&text("x")));
}

#[test]
fn focus_then_type_then_key_runs_to_the_end() {
    let lines = "focus #4\ntype \"a\"\nkey enter";
    let enter = InputKey::Key(Key::Named(NamedKey::Enter));

    let mut fake = unfocused();
    let result = run(Mode::Drive, &mut fake, lines);
    assert_eq!((result.done, result.stopped), (3, None));
    assert_eq!(
        fake.received(),
        [
            focus_action(4),
            text("a"),
            Received::Input(InputEvent::KeyDown(enter)),
            Received::Input(InputEvent::KeyUp(enter)),
        ]
    );

    let result = run(Mode::DryRun, &mut unfocused(), lines);
    assert_eq!((result.done, result.stopped), (3, None));
}

#[test]
fn a_disabled_focused_element_refuses_type_and_key() {
    // #5 is disabled, and here it holds focus.
    for mode in MODES {
        for line in [r#"type "x""#, "key tab"] {
            let mut fake = fake_with(tree_focused_on("Archive"));
            let result = run(mode, &mut fake, line);
            assert_eq!(
                stop_code(&result),
                Some(ErrorCode::Refused),
                "{mode:?}: {line}"
            );
            assert!(fake.received().is_empty(), "{mode:?}: {line}");
        }
    }
}

#[test]
fn a_typed_control_character_makes_the_next_key_stop() {
    let mut fake = fake();
    let result = run(Mode::Drive, &mut fake, "type \"a\\n\"\nkey enter");

    assert_eq!(result.done, 1);
    let stop = result.stopped.unwrap();
    assert_eq!((stop.line, stop.error.code), (2, ErrorCode::StaleRef));
    assert_eq!(fake.received(), [text("a\n")]);
}

#[test]
fn the_lines_that_cannot_move_focus_keep_it() {
    for first in ["focus #4", "wait 5", r#"type "plain text""#] {
        for mode in [Mode::DryRun, Mode::Drive] {
            let lines = format!("focus #4\n{first}\ntype \"a\"");
            let result = run(mode, &mut unfocused(), &lines);
            assert_eq!(result.stopped, None, "{mode:?}: {first}");
        }
    }
}

#[test]
fn every_other_line_leaves_focus_not_known() {
    for first in [
        "click #2",
        "move #2",
        "drag #2 #6",
        "scroll #6 down",
        "scroll down",
        "set #4 \"Sam\"",
        "key tab",
        "type \"a\\tb\"",
    ] {
        for mode in [Mode::DryRun, Mode::Drive] {
            let lines = format!("{first}\ntype \"a\"");
            let result = run(mode, &mut fake(), &lines);
            assert_eq!(result.done, 1, "{mode:?}: {first}");
            assert_eq!(
                stop_code(&result),
                Some(ErrorCode::StaleRef),
                "{mode:?}: {first}"
            );
        }
    }
}

#[test]
fn the_focus_check_comes_before_the_gate() {
    // A risk shortcut, but with focus not known the line is stale first.
    for mode in MODES {
        let result = run(mode, &mut unfocused(), "key alt+f4");
        assert_eq!(stop_code(&result), Some(ErrorCode::StaleRef), "{mode:?}");
    }
}

#[test]
fn a_line_the_platform_failed_leaves_focus_not_known() {
    let mut fake = fake();
    let mut session = session(Mode::Drive);
    let (number, _) = session.observe(&mut fake).unwrap();

    fake.fail_next(Error::new(ErrorCode::Io, "the OS said no"));
    let failed = session
        .run(&mut fake, number, &batch(r#"type "a""#))
        .unwrap();
    assert_eq!(stop_code(&failed), Some(ErrorCode::Io));

    let next = session
        .run(&mut fake, number, &batch(r#"type "b""#))
        .unwrap();
    assert_eq!(stop_code(&next), Some(ErrorCode::StaleRef));
    assert!(fake.received().is_empty());
}

#[test]
fn a_failed_observe_leaves_focus_not_known() {
    let mut fake = fake();
    let mut session = session(Mode::Drive);
    let (number, _) = session.observe(&mut fake).unwrap();

    fake.fail_next(Error::new(ErrorCode::Io, "the OS said no"));
    session.observe(&mut fake).unwrap_err();
    let result = session
        .run(&mut fake, number, &batch(r#"type "a""#))
        .unwrap();
    assert_eq!(stop_code(&result), Some(ErrorCode::StaleRef));
    assert!(fake.received().is_empty());
}

#[test]
fn typing_on_anything_but_a_text_field_leaves_focus_not_known() {
    // Focus is on the "Save draft" button: a typed character can press it
    // or jump elsewhere, so the next line may not trust where focus is.
    // Background mode cannot type at all.
    for mode in [Mode::DryRun, Mode::Drive] {
        let mut fake = fake_with(tree_focused_on("Save draft"));
        let result = run(mode, &mut fake, "type \"x\"\nkey enter");
        assert_eq!(result.done, 1, "{mode:?}");
        assert_eq!(stop_code(&result), Some(ErrorCode::StaleRef), "{mode:?}");
    }
}
