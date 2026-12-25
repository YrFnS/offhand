//! A session whose window has a menu open: no key and no click runs for
//! an element behind the menu, a click on one of the menu's items is
//! judged by that item, and `collapse` on the menu closes it.

use super::fixtures::{WINDOW, batch, fake_with, handle, stop_code, tree_with, window};
use super::fresh;
use super::own_input_tests::{observed, untouched};
use super::point_fixtures::click;
use crate::actions::Button;
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Bounds, Role};
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{Answer, ElementAction, InputEvent, RawElement, Window, WindowHandle};

pub(super) const MENU: WindowHandle = WindowHandle(8);

fn node(id: u64, role: Role, name: &str, bounds: (i32, i32, u32, u32)) -> RawElement {
    let mut node = RawElement::new(handle(id), role, name);
    let (x, y, width, height) = bounds;
    node.bounds = Some(Bounds {
        x,
        y,
        width,
        height,
    });
    node
}

/// A menu of the fixture window, inside it, at 300,50:
///
/// ```text
/// #1 menu      "Mail"        expanded, expand
/// #2 menuitem  "Contents"    no action       middle 400,62
/// #3 menuitem  "Delete all"  no action       middle 400,87
/// ```
///
/// With it open the fixture window's own elements are #4 to #11: "Save
/// draft" is #5, "Send" #6, the field "To" #7 and "Password" #11.
pub(super) fn menu() -> RawElement {
    let contents = node(31, Role::MenuItem, "Contents", (300, 50, 200, 25));
    let delete = node(32, Role::MenuItem, "Delete all", (300, 75, 200, 25));
    let mut root = node(30, Role::Menu, "Mail", (300, 50, 200, 50));
    (root.capabilities.expand, root.state.expanded) = (true, Some(true));
    root.children = vec![contents, delete];
    root
}

pub(super) fn menu_window() -> Window {
    Window {
        handle: MENU,
        title: String::new(),
        bounds: menu().bounds.unwrap(),
        focused: false,
        ..window()
    }
}

/// The fixture window with "Send" as a button that offers no press, so a
/// click on it is posted, and its name is a risk word.
pub(super) fn behind() -> RawElement {
    tree_with("Send", |send| send.capabilities.press = false)
}

/// That window with `menu()` open in front of it.
fn with_menu() -> FakePlatform {
    let mut fake = fake_with(behind());
    fake.set_menu(WINDOW, menu_window(), menu());
    fake
}

/// Observes in `mode`, lets `change` happen to the screen, then runs
/// `lines`: on the agent's own desktop in background mode, and on the
/// person's in the others.
pub(super) fn run_after(
    mode: Mode,
    fake: &mut FakePlatform,
    change: impl FnOnce(&mut FakePlatform),
    lines: &str,
) -> (Option<ErrorCode>, String) {
    let desktop = match mode {
        Mode::Background => Desktop::Own,
        Mode::Auto | Mode::Drive | Mode::DryRun | Mode::Guide => Desktop::Person,
    };
    let (mut session, number) = observed(mode, desktop, fake);
    change(fake);
    let ran = session.run(fake, number, &batch(lines)).unwrap();
    let said = ran.stopped.as_ref().map(|stop| stop.error.message.clone());
    (stop_code(&ran), said.unwrap_or_default())
}

pub(super) fn run(fake: &mut FakePlatform, lines: &str) -> Option<ErrorCode> {
    run_after(Mode::Background, fake, |_| {}, lines).0
}

/// Lines that post for an element of the window behind the menu, or for
/// a point: text and keys for a field, Enter for a password field, each
/// kind of click on a button named with a risk word and on a pixel, and the
/// wheel at one.
const BEHIND: [&str; 10] = [
    "focus #7\ntype \"hi\"",
    "focus #7\nkey enter",
    "focus #7\nkey down",
    "focus #11\nkey enter",
    "click #6",
    "click 240,210",
    "click #6 right",
    "click #5 double",
    "click 240,210 middle",
    "scroll 240,210 down 2",
];

#[test]
fn with_a_menu_open_nothing_is_posted_for_what_is_behind_it_and_nobody_is_asked() {
    for lines in BEHIND {
        let mut fake = with_menu();
        fake.answer(Answer::Yes);
        let (code, said) = run_after(Mode::Background, &mut fake, |_| {}, lines);
        assert_eq!(code, Some(ErrorCode::Refused), "{lines}");
        assert!(said.contains("a menu is open") && said.contains("`collapse`"));
        assert!(untouched(&fake) && fake.asked().is_empty(), "{lines}");
    }
    // Nor are keys for the menu itself: nothing says what they choose.
    let mut fake = with_menu();
    let mut focusable = menu();
    focusable.capabilities.focus = true;
    fake.set_menu(WINDOW, menu_window(), focusable);
    assert_eq!(
        run(&mut fake, "focus #1\nkey enter"),
        Some(ErrorCode::Refused)
    );
    assert!(untouched(&fake) && fake.asked().is_empty());
}

/// A menu takes the release of a drag for a choice, wherever on it the
/// button went down.
#[test]
fn with_a_menu_open_nothing_is_dragged_on_it_or_behind_it() {
    for line in ["drag #2 #3", "drag #2 #2", "drag #5 #7", "drag #6 500,300"] {
        let mut fake = with_menu();
        fake.answer(Answer::Yes);
        let (code, said) = run_after(Mode::Background, &mut fake, |_| {}, line);
        assert_eq!(code, Some(ErrorCode::Refused), "{line}");
        assert!(said.contains("a menu is open"), "{line}: {said}");
        assert!(untouched(&fake) && fake.asked().is_empty(), "{line}");
    }
}

#[test]
fn the_same_lines_run_once_the_menu_is_gone() {
    let closes = |fake: &mut FakePlatform| fake.close(MENU);
    for lines in BEHIND {
        let mut fake = with_menu();
        fake.answer(Answer::Yes);
        let (code, said) = run_after(Mode::Background, &mut fake, closes, lines);
        assert_eq!(code, None, "{lines}: {said}");
        let posts = if lines.ends_with("double") { 2 } else { 1 };
        assert_eq!(fake.posted().len(), posts, "{lines}");
        assert_eq!(fake.posted()[0].0, WINDOW, "{lines}");
    }
}

#[test]
fn a_menu_that_opens_between_the_look_and_the_post_refuses() {
    // The menu is not in the snapshot: the window's elements are #1 to #8.
    // The line's checks are told that no menu is open, the post that one is.
    let opens = |asks: usize| {
        move |fake: &mut FakePlatform| {
            fake.set_menu(WINDOW, menu_window(), menu());
            fake.open_menus_after(asks);
        }
    };
    for lines in ["focus #4\ntype \"hi\"", "focus #4\nkey enter", "click #3"] {
        let mut fake = fake_with(behind());
        fake.answer(Answer::Yes);
        let (code, _) = run_after(Mode::Background, &mut fake, opens(1), lines);
        assert_eq!(code, Some(ErrorCode::Refused), "{lines}");
        assert!(untouched(&fake), "{lines}");
    }
    // One that opens while a text is posted ends the text there: before
    // every part, and before what follows a tab is judged again.
    let mut fake = fake_with(behind());
    let lines = "focus #4\ntype \"a\\tb\"";
    let (code, said) = run_after(Mode::Background, &mut fake, opens(2), lines);
    assert_eq!(code, Some(ErrorCode::Refused));
    assert!(
        said.starts_with("the first 2 of the 3 characters were posted"),
        "{said}"
    );
    assert_eq!(fake.posted().len(), 1);
    // And each key of a `key` line asks again.
    let mut fake = fake_with(behind());
    let lines = "focus #4\nkey down*3";
    let (code, said) = run_after(Mode::Background, &mut fake, opens(3), lines);
    assert_eq!(code, Some(ErrorCode::Refused));
    assert!(
        said.starts_with("the first 2 of the 3 keys were posted"),
        "{said}"
    );
}

#[test]
fn a_click_on_an_item_of_the_menu_is_judged_by_its_name_and_posted_to_the_menu() {
    let mut fake = with_menu();
    assert_eq!(run(&mut fake, "click #2"), None);
    assert_eq!(fake.posted(), [(MENU, click(400, 62))]);
    assert!(fake.asked().is_empty());

    // "Delete all" matches a risk word: the person is asked about it.
    let mut fake = with_menu();
    assert_eq!(run(&mut fake, "click #3"), Some(ErrorCode::NeedsConfirm));
    assert_eq!(fake.asked().len(), 1);
    assert!(fake.asked()[0].0.contains("Delete all"));
    assert!(untouched(&fake));
    let mut fake = with_menu();
    fake.answer(Answer::Yes);
    assert_eq!(run(&mut fake, "click #3"), None);
    assert_eq!(fake.posted(), [(MENU, click(400, 87))]);
}

#[test]
fn a_name_reaches_an_item_of_the_open_menu_as_its_number_does() {
    for (named, numbered) in [
        (r#"click "Contents""#, "click #2"),
        (r#"click menuitem "Delete all""#, "click #3"),
        ("focus \"To\"\ntype \"hi\"", "focus #7\ntype \"hi\""),
        (r#"collapse menu "Mail""#, "collapse #1"),
    ] {
        for answer in [Answer::Yes, Answer::No] {
            let outcome = |lines: &str| {
                let mut fake = with_menu();
                fake.answer(answer);
                let ran = run_after(Mode::Background, &mut fake, |_| {}, lines);
                let reached = (fake.posted().to_vec(), fake.received().to_vec());
                (ran, reached, fake.asked().to_vec())
            };
            assert_eq!(outcome(named), outcome(numbered), "{named} {answer:?}");
        }
    }
    // A menu that opened since the caller looked is looked in too.
    let mut fake = fake_with(behind());
    let opens = |fake: &mut FakePlatform| fake.set_menu(WINDOW, menu_window(), menu());
    let line = r#"click "contents""#;
    assert_eq!(
        run_after(Mode::Background, &mut fake, opens, line),
        (None, String::new())
    );
    assert_eq!(fake.posted(), [(MENU, click(400, 62))]);
}

/// How many of the calls a fake can fail the line `click #2` makes before
/// its click is posted, the post among them.
fn calls_to_post(screen: impl Fn() -> FakePlatform) -> usize {
    let posts = |calls: usize| {
        let mut fake = screen();
        let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
        fake.fail_after(calls, Error::new(ErrorCode::Io, "scripted"));
        let _ = session.run(&mut fake, number, &batch("click #2"));
        !fake.posted().is_empty()
    };
    (0..20)
        .find(|calls| posts(*calls))
        .expect("the click is posted")
}

#[test]
fn an_item_is_read_once_more_before_its_click_and_must_be_where_it_was() {
    // A click on an element of the window itself, and one on an item of a
    // menu: the second reads its element one more time before the post.
    let plain = || {
        fake_with(tree_with("Save draft", |save| {
            save.capabilities.press = false
        }))
    };
    assert_eq!(calls_to_post(with_menu), calls_to_post(plain) + 1);

    // That read holds the item to what the line's checks read of it.
    let mut fake = with_menu();
    let (mut session, _) = observed(Mode::Background, Desktop::Own, &mut fake);
    session.observe(&mut fake).unwrap();
    let spot = fresh::named(&mut fake, session.snapshot.as_ref(), 2).unwrap();
    assert_eq!(fresh::there(&mut fake, &spot), Ok(()));
    let mut moved = menu();
    moved.children.swap(0, 1);
    (moved.children[0].bounds, moved.children[1].bounds) =
        (moved.children[1].bounds, moved.children[0].bounds);
    fake.set_menu(WINDOW, menu_window(), moved);
    let gone = fresh::there(&mut fake, &spot).unwrap_err();
    assert_eq!(gone.code, ErrorCode::StaleRef);
    let mut renamed = menu();
    renamed.children[0].name = "Delete all".to_owned();
    fake.set_menu(WINDOW, menu_window(), renamed);
    let gone = fresh::there(&mut fake, &spot).unwrap_err();
    assert_eq!(gone.code, ErrorCode::StaleRef);
}

#[test]
fn collapse_on_the_menu_and_an_action_behind_it_go_to_the_platform() {
    // The close line: one accessibility action on the menu's root.
    let mut fake = with_menu();
    assert_eq!(run(&mut fake, "collapse #1"), None);
    let closed = Received::Action(handle(30), ElementAction::Collapse);
    assert_eq!(fake.received(), [closed]);
    assert!(fake.posted().is_empty() && fake.asked().is_empty());

    // An action acts on the element it names, menu or no menu.
    let mut fake = with_menu();
    assert_eq!(run(&mut fake, "set #7 \"sam\"\nclick #5"), None);
    let set = Received::Action(handle(4), ElementAction::SetValue("sam".to_owned()));
    let press = Received::Action(handle(2), ElementAction::Press);
    assert_eq!(fake.received(), [set, press]);
    assert!(fake.posted().is_empty());
}

#[test]
fn drive_mode_sends_no_key_and_no_pointer_behind_an_open_menu() {
    for mode in [Mode::Drive, Mode::DryRun] {
        for lines in [
            "type \"hi\"",
            "key enter",
            "click #6",
            "click 240,210",
            "move #5",
        ] {
            let mut fake = with_menu();
            fake.answer(Answer::Yes);
            let (code, said) = run_after(mode, &mut fake, |_| {}, lines);
            assert_eq!(code, Some(ErrorCode::Refused), "{mode:?} {lines}");
            assert!(said.contains("a menu is open"), "{mode:?} {lines}: {said}");
            assert!(untouched(&fake) && fake.asked().is_empty(), "{lines}");
        }
    }
    // The pointer goes to an item of the menu, and a risky one asks first.
    let mut fake = with_menu();
    let (code, said) = run_after(Mode::Drive, &mut fake, |_| {}, "click #2");
    assert_eq!(code, None, "{said}");
    let moved = Received::Input(InputEvent::PointerMove { x: 400, y: 62 });
    let down = Received::Input(InputEvent::ButtonDown(Button::Left));
    assert_eq!(fake.received()[..2], [moved, down]);
    let mut fake = with_menu();
    let (code, _) = run_after(Mode::Drive, &mut fake, |_| {}, "click #3");
    assert_eq!(code, Some(ErrorCode::NeedsConfirm));
    assert_eq!(fake.asked().len(), 1);

    // A menu that opens after the line's checks stops the first event.
    let opens = |fake: &mut FakePlatform| {
        fake.set_menu(WINDOW, menu_window(), menu());
        fake.open_menus_after(1);
    };
    for lines in ["key down", "click #2"] {
        let mut fake = fake_with(behind());
        let (code, _) = run_after(Mode::Drive, &mut fake, opens, lines);
        assert_eq!(code, Some(ErrorCode::Refused), "{lines}");
        assert!(fake.received().is_empty(), "{lines}");
    }
}

#[test]
fn a_page_that_an_owned_window_shows_gets_no_posted_keys() {
    // A dialog of the window with a field that a web page draws.
    let dialog = WindowHandle(9);
    let mut field = node(41, Role::TextField, "Search", (710, 510, 200, 30));
    (field.capabilities.focus, field.capabilities.set_value) = (true, true);
    let mut root = node(40, Role::Window, "Sign in", (700, 500, 300, 200));
    root.children = vec![field];
    let shown = Window {
        handle: dialog,
        bounds: root.bounds.unwrap(),
        focused: false,
        ..window()
    };
    let mut fake = fake_with(behind());
    fake.set_owned(WINDOW, shown, root);
    fake.draw_in_a_page(handle(41), true);
    for lines in ["focus #2\ntype \"hi\"", "focus #2\nkey enter"] {
        assert_eq!(run(&mut fake, lines), Some(ErrorCode::Refused), "{lines}");
        assert!(untouched(&fake) && fake.asked().is_empty(), "{lines}");
    }
    // The same field in the session's own window takes them.
    let mut fake = fake_with(behind());
    fake.draw_in_a_page(handle(4), true);
    assert_eq!(run(&mut fake, "focus #4\ntype \"hi\""), None);
    assert_eq!(fake.posted().len(), 1);
}
