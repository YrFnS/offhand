//! Posted input on the agent's own desktop runs only while the person is
//! shown that desktop: the platform is asked before the safety gate and
//! before every post, and a no posts nothing more.

use super::fixtures::{batch, fake, fake_with, handle, tree, tree_with};
use super::own_input_tests::{key, observed, posted, text, untouched};
use super::point_fixtures::click;
use crate::actions::NamedKey;
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{Answer, ElementAction, RawElement};

/// The fixture screen with "Send", #3, named with a risk word, as a control
/// that takes focus and has no press action.
fn risky_button() -> RawElement {
    tree_with("Send", |send| {
        send.capabilities.focus = true;
        send.capabilities.press = false;
    })
}

/// Runs `lines` in a background session on the agent's own desktop, after
/// `script` said what the person is shown from then on. Gives how many
/// lines ran and the error that stopped the batch.
fn run_when(
    fake: &mut FakePlatform,
    script: impl FnOnce(&mut FakePlatform),
    lines: &str,
) -> (usize, Option<Error>) {
    let (mut session, number) = observed(Mode::Background, Desktop::Own, fake);
    script(fake);
    let ran = session.run(fake, number, &batch(lines)).unwrap();
    (ran.done, ran.stopped.map(|stop| stop.error))
}

/// The refusal says that posted input needs the watch window, and what
/// turns that window on.
fn says_why(error: &Error) {
    assert_eq!(error.code, ErrorCode::Refused, "{error}");
    for part in ["watch window", "`watch.show`", "`--no-watch`"] {
        assert!(error.message.contains(part), "{error}");
    }
}

#[test]
fn shown_each_line_is_posted_and_the_platform_is_asked_twice_for_it() {
    let mut fake = fake_with(tree_with("Save draft", |save| {
        save.capabilities.press = false;
    }));
    let lines = "focus #4\ntype \"hi\"\nkey tab\nclick #2\nclick 540,210";
    assert_eq!(run_when(&mut fake, |_| {}, lines), (5, None));
    let click = click(140, 210);
    let wanted = [text(4, "hi"), key(4, NamedKey::Tab), click.clone(), click];
    assert_eq!(posted(&fake), wanted);
    // Before the gate and before the post, for each of the four.
    assert_eq!(fake.shown_asked(), 8);
}

#[test]
fn not_shown_each_is_refused_with_nothing_posted_and_nobody_asked() {
    // Each of these waits for the person's yes while they are shown.
    let field = tree_with("To", |to| to.name = "Send to".to_owned());
    for (tree, lines, ran) in [
        (field, "focus #4\ntype \"a b\"", 1),
        (risky_button(), "focus #3\nkey enter", 1),
        (risky_button(), "click #3", 0),
        (tree(), "click 640,210", 0),
    ] {
        let mut fake = fake_with(tree);
        fake.answer(Answer::Yes);
        let (done, error) = run_when(&mut fake, |fake| fake.set_shown(false), lines);
        let error = error.unwrap_or_else(|| panic!("{lines} ran with nobody shown it"));
        says_why(&error);
        assert_eq!(done, ran, "{lines}");
        assert!(fake.asked().is_empty(), "{lines}: the person was asked");
        assert!(untouched(&fake), "{lines}");
    }
}

#[test]
fn a_window_lost_part_way_stops_the_rest_and_says_how_much_was_posted() {
    // The line asks once before the gate, then once before each post.
    let long: String = ('a'..='z').cycle().take(250).collect();
    let typed = format!("focus #4\ntype \"{long}\"");
    for (lines, answers, sent, said) in [
        (typed.as_str(), 2, 1, "the first 100 of the 250 characters"),
        (typed.as_str(), 3, 2, "the first 200 of the 250 characters"),
        ("focus #4\nkey tab*4", 2, 1, "the first 1 of the 4 keys"),
        ("focus #4\nkey tab end*3", 4, 3, "the first 3 of the 4 keys"),
    ] {
        let mut fake = fake();
        let lose = |fake: &mut FakePlatform| fake.lose_shown_after(answers);
        let (done, error) = run_when(&mut fake, lose, lines);
        let error = error.unwrap_or_else(|| panic!("{lines} ran to its end"));
        says_why(&error);
        let told = format!("{said} were posted, and then: ");
        assert!(error.message.starts_with(&told), "{error}");
        assert_eq!((done, fake.posted().len()), (1, sent), "{lines}");
    }
}

#[test]
fn a_window_lost_while_the_person_is_asked_posts_nothing_after_their_yes() {
    let mut fake = fake_with(risky_button());
    fake.answer(Answer::Yes);
    let lose = |fake: &mut FakePlatform| fake.lose_shown_after(1);
    let (done, error) = run_when(&mut fake, lose, "focus #3\nkey enter");
    says_why(&error.expect("the window was gone when the line ran"));
    assert_eq!((done, fake.asked().len()), (1, 1));
    assert!(untouched(&fake));
}

#[test]
fn an_accessibility_action_and_focus_run_with_nobody_shown_and_ask_nothing() {
    let mut fake = fake();
    let lines = "click #2\nset #4 \"x\"\nfocus #4";
    let not_shown = |fake: &mut FakePlatform| fake.set_shown(false);
    assert_eq!(run_when(&mut fake, not_shown, lines), (3, None));
    let press = Received::Action(handle(2), ElementAction::Press);
    assert_eq!(fake.received().first(), Some(&press));
    assert_eq!(fake.received().len(), 2);
    assert_eq!((fake.posted().len(), fake.shown_asked()), (0, 0));
}

#[test]
fn the_persons_desktop_never_asks_whether_it_is_shown() {
    for mode in [Mode::Background, Mode::Drive] {
        for line in ["type \"hi\"", "key tab", "click #2", "click 540,210"] {
            let mut fake = fake();
            let (mut session, number) = observed(mode, Desktop::Person, &mut fake);
            session.run(&mut fake, number, &batch(line)).unwrap();
            assert_eq!(fake.shown_asked(), 0, "{mode:?}: {line}");
            assert!(fake.posted().is_empty(), "{mode:?}: {line}");
        }
    }
}
