//! Posted input on the agent's own desktop: where `type` and `key` go,
//! what the safety gate judges first, what stays refused, and that the
//! person's desktop gets none of it.

use super::Session;
use super::fixtures::{MODES, WINDOW, batch, fake, fake_with, handle, show, stop_code, tree_with};
use super::point_fixtures::picture;
use super::stop_key_tests::{is_stopped_at, moments, quiet};
use crate::actions::{Key, NamedKey};
use crate::config::{Actions, Limits};
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{Answer, ElementAction, Posted, RawElement};
use crate::safety::RiskRules;

const NAMED: &str = "background mode on the agent's own desktop cannot do this: ";

/// The risk words of the fixtures, two risk keys, one a posted key can
/// press and one that holds a modifier, and the pages that get keys.
fn rules() -> RiskRules {
    let of = |items: &[&str]| -> Vec<String> { items.iter().map(|&item| item.into()).collect() };
    let (keys, pages) = (of(&["f5", "alt+f4"]), of(&["https"]));
    RiskRules::new(&of(&["send", "delete"]), &keys, &pages).unwrap()
}

/// A session in `mode` on `desktop` that has observed the fixture window
/// with a picture a pixel of which is a screen point, and its snapshot.
/// The person is shown the agent's own desktop from here on.
pub(super) fn observed(mode: Mode, desktop: Desktop, fake: &mut FakePlatform) -> (Session, u64) {
    fake.set_shown(desktop == Desktop::Own);
    let session = Session::new(WINDOW, mode, rules(), Limits::default(), Actions::default());
    let mut session = session.with_pause(|_| {}).on_desktop(desktop).unwrap();
    let (number, _) = session.observe(fake).unwrap();
    session.pictured(picture(1200, 600));
    (session, number)
}

/// Runs `lines` in a new background session on the agent's own desktop,
/// and gives the code the batch stopped with.
pub(super) fn run(fake: &mut FakePlatform, lines: &str) -> Option<ErrorCode> {
    let (mut session, number) = observed(Mode::Background, Desktop::Own, fake);
    stop_code(&session.run(fake, number, &batch(lines)).unwrap())
}

/// The fixture screen with "Send", #3, as a control that can take focus
/// and has no press action.
pub(super) fn send_takes_keys() -> RawElement {
    tree_with("Send", |send| {
        send.capabilities.focus = true;
        send.capabilities.press = false;
    })
}

pub(super) fn text(id: u64, text: &str) -> Posted {
    let (to, text) = (handle(id), text.to_owned());
    Posted::Text { to, text }
}

pub(super) fn key(id: u64, key: NamedKey) -> Posted {
    let (to, key) = (handle(id), Key::Named(key));
    Posted::Key { to, key }
}

/// What the fake was handed to post, all of it for the session's window.
pub(super) fn posted(fake: &FakePlatform) -> Vec<Posted> {
    let window = |(window, what): &(_, Posted)| {
        assert_eq!(*window, WINDOW);
        what.clone()
    };
    fake.posted().iter().map(window).collect()
}

/// True when nothing was posted, and no action and no real input reached
/// the platform either.
pub(super) fn untouched(fake: &FakePlatform) -> bool {
    fake.posted().is_empty() && fake.received().is_empty()
}

#[test]
fn type_and_key_go_to_the_element_a_focus_line_named() {
    let mut fake = fake();
    let lines = "focus #4\ntype \"hi\"\nkey tab*2 end";
    assert_eq!(run(&mut fake, lines), None);
    let tab = key(4, NamedKey::Tab);
    let wanted = [text(4, "hi"), tab.clone(), tab, key(4, NamedKey::End)];
    assert_eq!(posted(&fake), wanted);
    // `focus` itself asked nothing of the platform.
    assert!(fake.received().is_empty(), "{:?}", fake.received());

    // A later `focus` moves the target.
    let mut fake = fake_with(send_takes_keys());
    let lines = "focus #4\nfocus #3\nkey tab";
    assert_eq!(run(&mut fake, lines), None);
    assert_eq!(posted(&fake), [key(3, NamedKey::Tab)]);
}

#[test]
fn with_no_target_the_line_is_refused_and_says_how_to_name_one() {
    for line in ["type \"hi\"", "key tab"] {
        let mut fake = fake();
        let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
        let stop = session
            .run(&mut fake, number, &batch(line))
            .unwrap()
            .stopped;
        let stop = stop.unwrap_or_else(|| panic!("{line} ran"));
        assert_eq!(stop.error.code, ErrorCode::Refused, "{line}");
        assert!(stop.error.message.contains("`focus #N`"), "{stop:?}");
        assert!(untouched(&fake), "{line}");

        // A target is of the snapshot it was named in.
        let named = session.run(&mut fake, number, &batch("focus #4")).unwrap();
        assert_eq!(named.stopped, None);
        let (number, _) = session.observe(&mut fake).unwrap();
        let after = session.run(&mut fake, number, &batch(line)).unwrap();
        assert_eq!(stop_code(&after), Some(ErrorCode::Refused), "{line}");
        assert!(untouched(&fake), "{line}");
    }
    // An element that cannot take focus is no target: #2 is a button.
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
    let named = session.run(&mut fake, number, &batch("focus #2")).unwrap();
    assert_eq!(stop_code(&named), Some(ErrorCode::Unsupported));
    let typed = session
        .run(&mut fake, number, &batch("type \"x\""))
        .unwrap();
    assert_eq!(stop_code(&typed), Some(ErrorCode::Refused));
    assert!(untouched(&fake));
}

#[test]
fn the_target_is_read_again_when_the_line_runs() {
    let renamed = tree_with("To", |to| to.name = "Bcc".to_owned());
    let disabled = tree_with("To", |to| to.state.enabled = false);
    for (now, code) in [
        (renamed, ErrorCode::StaleRef),
        (disabled, ErrorCode::Refused),
    ] {
        let mut fake = fake();
        let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
        let named = session.run(&mut fake, number, &batch("focus #4")).unwrap();
        assert_eq!(named.stopped, None);
        show(&mut fake, now);
        for line in ["type \"x\"", "key tab"] {
            let ran = session.run(&mut fake, number, &batch(line)).unwrap();
            assert_eq!(stop_code(&ran), Some(code), "{line}");
        }
        assert!(untouched(&fake));
    }
}

#[test]
fn an_element_its_parent_draws_takes_no_keys_and_the_line_says_so() {
    for line in ["type \"x\"", "key tab"] {
        let mut fake = fake();
        fake.draw_by_parent(handle(4));
        let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
        let lines = batch(&format!("focus #4\n{line}"));
        let ran = session.run(&mut fake, number, &lines).unwrap();
        let stop = ran.stopped.unwrap_or_else(|| panic!("{line} ran"));
        assert_eq!((ran.done, stop.line), (1, 2), "{line}");
        assert_eq!(stop.error.code, ErrorCode::Unsupported, "{line}");
        assert!(stop.error.message.contains("no window of its own"));
        assert!(untouched(&fake), "{line}");
    }
}

/// Each line the gate stops opens one question, and without a yes nothing
/// is posted; with a yes the line is.
pub(super) fn asks(tree: &RawElement, lines: &str, wanted: &[Posted]) {
    let mut fake = fake_with(tree.clone());
    assert_eq!(
        run(&mut fake, lines),
        Some(ErrorCode::NeedsConfirm),
        "{lines}"
    );
    assert_eq!(fake.asked().len(), 1, "{lines}");
    assert!(untouched(&fake), "{lines}: posted before the answer");

    let mut fake = fake_with(tree.clone());
    fake.answer(Answer::Yes);
    assert_eq!(run(&mut fake, lines), None, "{lines}");
    assert_eq!(fake.asked().len(), 1, "{lines}");
    assert_eq!(posted(&fake), wanted, "{lines}");
}

#[test]
fn a_password_field_waits_for_the_persons_yes() {
    let tree = super::fixtures::tree();
    asks(&tree, "focus #8\ntype \"secret\"", &[text(8, "secret")]);
    // And the question does not show the text.
    let mut fake = fake();
    run(&mut fake, "focus #8\ntype \"secret\"");
    let (question, _) = &fake.asked()[0];
    assert!(!question.contains("secret"), "{question}");
}

#[test]
fn a_space_enter_and_the_space_key_on_a_risky_control_ask() {
    // A field named with a risk word, and a button named with one.
    let field = tree_with("To", |to| to.name = "Send to".to_owned());
    let button = send_takes_keys();
    asks(&field, "focus #4\ntype \"a b\"", &[text(4, "a b")]);
    asks(&button, "focus #3\nkey enter", &[key(3, NamedKey::Enter)]);
    asks(&button, "focus #3\nkey space", &[key(3, NamedKey::Space)]);
    // What does not press the control is posted unasked, and so is all of
    // it on a control with no risk word.
    for (tree, lines, posts) in [
        (&field, "focus #4\ntype \"ab\"\nkey tab", 2),
        (&button, "focus #3\nkey tab", 1),
        (&button, "focus #4\ntype \"a b\"\nkey enter space", 3),
    ] {
        let mut fake = fake_with(tree.clone());
        assert_eq!(run(&mut fake, lines), None, "{lines}");
        assert!(fake.asked().is_empty(), "{lines}");
        assert_eq!(fake.posted().len(), posts, "{lines}");
    }
}

#[test]
fn a_risk_shortcut_asks_and_one_that_holds_a_modifier_is_refused_unasked() {
    let tree = super::fixtures::tree();
    asks(&tree, "focus #4\nkey f5", &[key(4, NamedKey::F(5))]);
    // It cannot run there, so nobody is asked about it.
    let mut fake = fake();
    fake.answer(Answer::Yes);
    assert_eq!(
        run(&mut fake, "focus #4\nkey alt+f4"),
        Some(ErrorCode::NeedsDrive)
    );
    assert!(fake.asked().is_empty());
    assert!(untouched(&fake));
}

#[test]
fn a_posted_click_is_judged_as_a_press_is() {
    let click = |x, y| Posted::Click { x, y };
    // By number, on an element named with a risk word that has no action.
    asks(&send_takes_keys(), "click #3", &[click(240, 210)]);
    // By point, on what is at the pixel: "Send" is at 640,210 of the picture.
    asks(
        &super::fixtures::tree(),
        "click 640,210",
        &[click(240, 210)],
    );

    // "Save draft" is at 540,210, and matches no risk word.
    let mut fake = fake();
    assert_eq!(run(&mut fake, "click 540,210"), None);
    assert!(fake.asked().is_empty());
    assert_eq!(posted(&fake), [click(140, 210)]);
    // "Archive", at 740,210, is disabled.
    let mut archive = fake_with(super::fixtures::tree());
    let disabled = run(&mut archive, "click 740,210");
    assert_eq!(disabled, Some(ErrorCode::Refused));
    assert!(untouched(&archive));
}

#[test]
fn a_click_by_number_is_posted_only_where_the_element_has_no_action() {
    let mut fake = fake();
    assert_eq!(run(&mut fake, "click #2"), None);
    let press = Received::Action(handle(2), ElementAction::Press);
    assert_eq!(fake.received(), [press]);
    assert!(fake.posted().is_empty());

    let no_action = tree_with("Save draft", |save| save.capabilities.press = false);
    let mut fake = fake_with(no_action);
    assert_eq!(run(&mut fake, "click #2"), None);
    assert!(fake.received().is_empty());
    assert_eq!(posted(&fake), [Posted::Click { x: 140, y: 210 }]);

    // #7 has no action and no place on screen: nowhere to post a click.
    let mut nowhere = fake_with(super::fixtures::tree());
    assert_eq!(run(&mut nowhere, "click #7"), Some(ErrorCode::Refused));
    assert!(untouched(&nowhere));
}

/// A long text goes out in parts, and the person's stop between two of
/// them ends the line there: what was posted stays, the rest never is.
#[test]
fn a_long_text_is_posted_in_parts_with_a_look_at_the_stop_key_between() {
    let long: String = ('a'..='z').cycle().take(250).collect();
    let lines = batch(&format!("focus #4\ntype \"{long}\""));
    let parts = |fake: &FakePlatform| -> Vec<String> {
        let text = |posted: Posted| match posted {
            Posted::Text { text, .. } => text,
            Posted::Click { .. } | Posted::Key { .. } => panic!("{posted:?} was posted"),
        };
        posted(fake).into_iter().map(text).collect()
    };

    let mut fake = fake_with(super::fixtures::tree());
    let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
    let ran = session.run(&mut fake, number, &lines).unwrap();
    assert_eq!(ran.stopped, None);
    let sizes: Vec<usize> = parts(&fake).iter().map(String::len).collect();
    assert_eq!((sizes, parts(&fake).concat()), (vec![100, 100, 50], long));

    // Two looks for each line, before it and when it has passed its
    // checks; the fifth is the one before the second part.
    let mut fake = fake_with(super::fixtures::tree());
    let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
    quiet(&mut fake, 4);
    fake.press(&moments([0, 100]));
    let ran = session.run(&mut fake, number, &lines).unwrap();
    is_stopped_at(&ran, 2);
    assert_eq!(parts(&fake).len(), 1, "the rest was not posted");
    assert!(session.stopped());

    // A part the platform refuses ends the line, which says how far it got.
    let mut fake = fake_with(super::fixtures::tree());
    fake.post_only(2);
    let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
    let stop = session.run(&mut fake, number, &lines).unwrap().stopped;
    let error = stop.expect("the third part was refused").error;
    assert_eq!(error.code, ErrorCode::Io);
    let said = "the first 200 of the 250 characters were posted, and then: ";
    assert!(error.message.starts_with(said), "{error:?}");
}

#[test]
fn what_stays_refused_there_needs_drive_and_posts_nothing() {
    for line in [
        "move #2",
        "move 10,10",
        "drag #2 #4",
        "drag 540,210 10,10",
        "click #2 right",
        "click #7 double",
        "click #2 shift",
        "click 540,210 right",
        "click 540,210 double",
        "scroll 10,10 down",
        "scroll down 2",
        "key ctrl+t",
        "key shift+a",
        // Not the plain key before the one that holds a modifier either.
        "key tab ctrl+t",
        // Named with a risk word, "Send", or a risk shortcut: nobody is
        // asked about a line that cannot run.
        "move #3",
        "drag #3 #2",
        "drag 540,210 640,210",
        "click #3 right",
        "click #3 double",
        "click #3 ctrl",
        "click 640,210 right",
        "key alt+f4",
    ] {
        let mut fake = fake();
        fake.answer(Answer::Yes);
        let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
        let lines = batch(&format!("focus #4\n{line}"));
        let ran = session.run(&mut fake, number, &lines).unwrap();
        let stop = ran.stopped.unwrap_or_else(|| panic!("{line} ran"));
        assert_eq!((ran.done, stop.line), (1, 2), "{line}");
        assert_eq!(stop.error.code, ErrorCode::NeedsDrive, "{line}");
        assert!(stop.error.message.starts_with(NAMED), "{line}: {stop:?}");
        assert!(fake.asked().is_empty(), "{line}: the person was asked");
        assert!(untouched(&fake), "{line}");
    }
}

#[test]
fn on_the_persons_desktop_nothing_is_posted_to_a_window_in_any_mode() {
    let no_action = tree_with("Save draft", |save| save.capabilities.press = false);
    for mode in MODES {
        for line in [
            "focus #4",
            "type \"hi\"",
            "key tab",
            "click #2",
            "click 540,210",
        ] {
            let mut fake = fake_with(no_action.clone());
            let (mut session, number) = observed(mode, Desktop::Person, &mut fake);
            session.run(&mut fake, number, &batch(line)).unwrap();
            assert!(fake.posted().is_empty(), "{mode:?}: {line}");
        }
    }
    // And background mode there answers each as it did before.
    let said = |line: &str| {
        let mut fake = fake_with(no_action.clone());
        let (mut session, number) = observed(Mode::Background, Desktop::Person, &mut fake);
        let ran = session.run(&mut fake, number, &batch(line)).unwrap();
        let stop = ran.stopped.unwrap_or_else(|| panic!("{line} ran"));
        assert_eq!(stop.error.code, ErrorCode::NeedsDrive, "{line}");
        assert!(fake.received().is_empty(), "{line}");
        stop.error.message
    };
    let because = |why: &str| format!("background mode cannot do this: {why}");
    assert_eq!(said("type \"hi\""), because("`type` uses the keyboard"));
    assert_eq!(said("key tab"), because("`key` uses the keyboard"));
    assert_eq!(said("click #2"), because("the element has no press action"));
    let point = because("only the pointer reaches a point");
    assert_eq!(said("click 540,210"), point);
}
