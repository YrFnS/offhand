//! Lines that call their element by name and that the agent's own desktop
//! posts to: what the button goes down on, what the second click finds and
//! what a drag ends on are judged as for a line that gives a number.

use super::fixtures::{batch, fake_with, show, tree, tree_with, window};
use super::names_tests::millis;
use super::own_input_tests::{observed, posted};
use super::own_mouse_tests::holding;
use super::point_fixtures::{Change, Desk};
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::{Answer, DragPart, Posted, RawElement};

/// What came of a batch: the error it stopped with, what was posted, and
/// how often the person was asked.
type Outcome = (Option<Error>, Vec<Posted>, usize);

/// "Save draft", which the pointer alone presses, with the button `inside`
/// over its middle.
fn covered(inside: &str) -> RawElement {
    let mut tree = holding("Save draft", inside, (140, 210));
    tree.children[0].capabilities.focus = true;
    tree
}

/// Runs `lines` on `tree`, which `answers` changes with each post.
fn outcome(tree: RawElement, answers: Option<Change>, answer: Answer, lines: &str) -> Outcome {
    let mut desk = Desk::new();
    desk.fake = fake_with(tree);
    desk.fake.answer(answer);
    desk.answers = answers;
    let (session, number) = observed(Mode::Background, Desktop::Own, &mut desk.fake);
    let mut session = session.with_pause(desk.fake.sleeper());
    let ran = session.run(&mut desk, number, &batch(lines)).unwrap();
    let error = ran.stopped.map(|stop| stop.error);
    (error, posted(&desk.fake), desk.fake.asked().len())
}

fn is_refused_for(risky: &str, (error, _, asked): &Outcome, line: &str) {
    let error = error.as_ref().unwrap_or_else(|| panic!("{line} ran"));
    assert_eq!(error.code, ErrorCode::Refused, "{line}: {error}");
    assert!(error.message.contains(risky), "{line}: {error}");
    assert_eq!(*asked, 0, "{line}");
}

#[test]
fn a_named_element_that_a_risky_one_covers_is_refused_as_a_numbered_one_is() {
    // An access key's mark hides no risk word.
    for inside in ["Delete all", "De&lete all"] {
        for (named, numbered) in [
            (r#"click "Save draft""#, "click #2"),
            (r#"click button "save draft" right"#, "click #2 right"),
            (r#"click "Save draft" double"#, "click #2 double"),
            (r#"drag "Save draft" "To""#, "drag #2 #5"),
            (r#"drag field "To" "Save draft""#, "drag #5 #2"),
            (r#"drag #5 "Save draft""#, "drag #5 #2"),
        ] {
            let ran = |line| outcome(covered(inside), None, Answer::Yes, line);
            let by_name = ran(named);
            is_refused_for(inside, &by_name, named);
            assert_eq!(by_name.1, [], "{named}");
            assert_eq!(by_name, ran(numbered), "{named}");
        }
    }
}

#[test]
fn a_named_element_with_a_risk_word_is_asked_about_as_a_numbered_one_is() {
    for (named, numbered) in [
        (r#"click "Send" right"#, "click #3 right"),
        (r#"click "Send" double"#, "click #3 double"),
        (r#"drag "To" "Send""#, "drag #4 #3"),
    ] {
        for answer in [Answer::Yes, Answer::No] {
            let ran = |line| outcome(tree(), None, answer, line);
            let by_name = ran(named);
            assert_eq!(by_name.2, 1, "{named}");
            assert_eq!(by_name.1.is_empty(), answer == Answer::No, "{named}");
            assert_eq!(by_name, ran(numbered), "{named}");
        }
    }
}

/// The first half of a line can bring up what the second lands on.
#[test]
fn what_the_first_press_brings_up_is_judged_for_a_name_too() {
    let over_save: Change = |fake| show(fake, covered("Delete all"));
    let over_to: Change = |fake| show(fake, holding("To", "Delete all", (200, 115)));
    for (named, numbered, answers) in [
        (r#"click "Save draft" double"#, "click #2 double", over_save),
        (r#"drag "Save draft" "To""#, "drag #2 #4", over_to),
    ] {
        let takes_focus = || {
            tree_with("Save draft", |save| {
                save.capabilities.press = false;
                save.capabilities.focus = true;
            })
        };
        let ran = |line| outcome(takes_focus(), Some(answers), Answer::Yes, line);
        let by_name = ran(named);
        is_refused_for("Delete all", &by_name, named);
        assert_eq!(by_name, ran(numbered), "{named}");
        let last = by_name.1.last().expect("the first press was posted");
        let harmless = match last {
            Posted::Click { double, .. } => !double,
            Posted::Drag { part, .. } => *part == DragPart::LetGo,
            Posted::Wheel { .. }
            | Posted::Text { .. }
            | Posted::Key { .. }
            | Posted::Held { .. } => false,
        };
        assert!(harmless, "{named}: {last:?}");
    }
}

/// After a line that acted a name is looked up once the window rests, and
/// what lies over it then is what counts.
#[test]
fn a_name_found_after_a_rest_is_judged_by_what_covers_it_then() {
    for line in [
        r#"click "Save draft" right"#,
        r#"click "Save draft" double"#,
        r#"drag "Save draft" "To""#,
        r#"drag "To" "Save draft""#,
    ] {
        let ran = |inside: &str| {
            let mut fake = fake_with(tree());
            let (session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
            let session = session.with_pause(fake.sleeper());
            let mut session = session.with_clock(fake.clock());
            fake.set_window_after(millis(100), window(), covered(inside));
            let lines = format!("focus \"To\"\n{line}");
            let ran = session.run(&mut fake, number, &batch(&lines)).unwrap();
            let error = ran.stopped.map(|stop| stop.error);
            (error, posted(&fake), fake.asked().len())
        };
        let risky = ran("Delete all");
        is_refused_for("Delete all", &risky, line);
        assert_eq!(risky.1, [], "{line}");
        let (error, posts, _) = ran("Apples");
        assert_eq!(error, None, "{line}");
        assert!(!posts.is_empty(), "{line}");
    }
}
