//! A name that a window, a list or another element with elements inside it
//! has too: the middle of such a one is something else, so a line that
//! presses there by its title would press what nobody named.

use super::fixtures::{WINDOW, batch, fake, fake_with, handle, run, show, tree, tree_with, window};
use super::names_tests::{millis, timed};
use super::own_input_tests::{observed as own, posted};
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::perception::{Bounds, Capabilities, Role};
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{ElementAction, RawElement, Window, WindowHandle};

/// Every role whose elements have others inside them.
const HOLDERS: [Role; 8] = [
    Role::Window,
    Role::Dialog,
    Role::Document,
    Role::Group,
    Role::List,
    Role::Menu,
    Role::Heading,
    Role::Other,
];

/// `tree()` whose window is called "Sign in", with a `holder` of that name
/// in the middle of it, and "Save draft" called "Sign In". The holder takes
/// the keyboard, as a web page does.
fn titled(holder: Role) -> RawElement {
    let mut root = tree_with("Save draft", |save| save.name = "Sign In".to_owned());
    root.name = "Sign in".to_owned();
    root.capabilities.focus = true;
    let mut page = RawElement::new(handle(30), holder, "Sign in");
    page.bounds = Some(Bounds {
        x: 0,
        y: 0,
        width: 400,
        height: 400,
    });
    page.capabilities.focus = true;
    root.children.push(page);
    root
}

/// `tree` without the button "Sign In", which has not loaded yet.
fn loading(mut tree: RawElement) -> RawElement {
    tree.children.remove(0);
    tree
}

/// The error `line` stops with, with nothing done, in drive mode and on the
/// agent's own desktop, where a click is posted too.
fn refused(tree: &RawElement, line: &str) -> String {
    let mut said = String::new();
    for (mode, desktop) in [
        (Mode::Drive, Desktop::Person),
        (Mode::Background, Desktop::Own),
    ] {
        let mut fake = fake_with(tree.clone());
        let mut session = timed(mode, &fake).on_desktop(desktop).unwrap();
        let ran = session.run(&mut fake, 0, &batch(line)).unwrap();
        let stop = ran.stopped.unwrap_or_else(|| panic!("{line} ran"));
        assert_eq!(stop.error.code, ErrorCode::StaleRef, "{line}");
        assert!(fake.received().is_empty() && posted(&fake).is_empty());
        said = stop.error.message;
    }
    said
}

#[test]
fn a_click_takes_the_button_and_not_what_has_the_very_name() {
    for holder in HOLDERS {
        for line in [r#"click "Sign in""#, r#"click "sign in""#] {
            let (mut by_name, mut by_number) =
                (fake_with(titled(holder)), fake_with(titled(holder)));
            assert_eq!(run(Mode::Drive, &mut by_name, line).stopped, None);
            run(Mode::Drive, &mut by_number, "click #2");
            assert!(!by_name.received().is_empty());
            assert_eq!(by_name.received(), by_number.received(), "{holder:?}");

            let mut fake = fake_with(titled(holder));
            let (mut session, number) = own(Mode::Background, Desktop::Own, &mut fake);
            let ran = session.run(&mut fake, number, &batch(line)).unwrap();
            assert_eq!(ran.stopped, None, "{holder:?}");
            let press = Received::Action(handle(2), ElementAction::Press);
            assert_eq!(fake.received(), [press], "{holder:?}");
        }
    }
}

#[test]
fn a_title_is_not_pressed_while_the_button_has_not_loaded() {
    for holder in HOLDERS {
        let title = titled(holder);
        let role = holder.word();
        refused(&loading(title.clone()), r#"click "Sign in""#);
        // Not when the line says its role either.
        refused(
            &loading(title.clone()),
            &format!(r#"click {role} "Sign in""#),
        );
        // The button is taken once it is there.
        let mut fake = fake_with(loading(title.clone()));
        fake.set_window_after(millis(350), window(), title);
        let mut session = timed(Mode::Background, &fake);
        let ran = session.run(&mut fake, 0, &batch(r#"click "Sign in""#));
        assert_eq!(ran.unwrap().stopped, None);
        let press = Received::Action(handle(2), ElementAction::Press);
        assert_eq!(fake.received(), [press], "{holder:?}");
    }
}

#[test]
fn a_holder_that_takes_the_command_itself_and_a_control_are_both_told() {
    let press = Capabilities {
        press: true,
        ..Capabilities::default()
    };
    let mut card = titled(Role::Group);
    card.children.last_mut().unwrap().capabilities = press;
    let said = refused(&card, r#"click "Sign in""#);
    assert!(said.contains("the name of 2 elements"), "{said}");
    assert!(said.contains("#2 button \"Sign In\" click; #9 group \"Sign in\" click"));
    // It lists the command, so with nothing else of the name it is meant.
    let mut fake = fake_with(loading(card));
    let mut session = timed(Mode::Background, &fake);
    let ran = session.run(&mut fake, 0, &batch(r#"click "Sign in""#));
    assert_eq!(ran.unwrap().stopped, None);
    let pressed = Received::Action(handle(30), ElementAction::Press);
    assert_eq!(fake.received(), [pressed]);

    // What is typed next goes where `focus` went.
    let mut page = titled(Role::Document);
    page.children[2].name = "Sign In:".to_owned();
    page.capabilities.focus = false;
    let said = refused(&page, r#"focus "Sign in""#);
    assert!(said.contains("the name of 2 elements"), "{said}");
    assert!(said.contains("#4 field \"Sign In:\"") && said.contains("#9 document"));
}

#[test]
fn a_drag_starts_at_no_title_and_ends_at_none_a_control_has_too() {
    for holder in HOLDERS {
        let page = loading(titled(holder));
        refused(&page, r#"drag "Sign in" "Inbox""#);
    }
    // In the middle of a page is whatever is there; a list is dropped into.
    for title in [Role::Window, Role::Dialog, Role::Document] {
        refused(&loading(titled(title)), r#"drag "To" "Sign in""#);
    }
    for (line, numbered) in [
        (r#"drag "To" list "Sign in""#, "drag #4 #9"),
        (r#"drag "To" button "Sign in""#, "drag #4 #2"),
    ] {
        let list = titled(Role::List);
        let (mut by_name, mut by_number) = (fake_with(list.clone()), fake_with(list));
        assert_eq!(run(Mode::Drive, &mut by_name, line).stopped, None, "{line}");
        run(Mode::Drive, &mut by_number, numbered);
        assert_eq!(by_name.received(), by_number.received(), "{line}");
    }
    let said = refused_in_drive(titled(Role::List), r#"drag "To" "Sign in""#);
    assert!(
        said.contains("#2 button") && said.contains("#9 list"),
        "{said}"
    );
}

fn refused_in_drive(tree: RawElement, line: &str) -> String {
    let mut fake = fake_with(tree);
    let ran = run(Mode::Drive, &mut fake, line);
    assert!(fake.received().is_empty(), "{line}");
    ran.stopped.expect("the line stops").error.message
}

/// `tree()` disabled, with a dialog in front of it that has a "Save draft"
/// of its own.
fn behind_a_dialog() -> FakePlatform {
    let mut fake = fake();
    let mut behind = tree();
    behind.state.enabled = false;
    show(&mut fake, behind);
    let mut dialog = tree();
    dialog.children.truncate(1);
    (dialog.handle, dialog.children[0].handle) = (handle(91), handle(90));
    let place = Window {
        handle: WindowHandle(8),
        ..window()
    };
    fake.set_owned(WINDOW, place, dialog);
    fake
}

#[test]
fn two_of_one_role_are_told_apart_by_number_and_not_by_role() {
    // The window behind a dialog may be the one that was meant: the caller
    // was shown its button, and did not know that the dialog would come.
    let mut fake = behind_a_dialog();
    let mut session = timed(Mode::Background, &fake);
    let ran = session.run(&mut fake, 0, &batch(r#"click "Save draft""#));
    let said = ran.unwrap().stopped.unwrap().error.message;
    assert!(fake.received().is_empty());
    assert!(said.contains("the name of 2 elements"), "{said}");
    assert!(said.contains("they have one role, so use the number"));
    assert!(said.contains("#2 button") && said.contains("#4 button"));
    // The number it lists is the one the next look has too.
    let number = session.observe(&mut fake).unwrap().0;
    let ran = session.run(&mut fake, number, &batch("click #2")).unwrap();
    assert_eq!(ran.stopped, None);
    let pressed = Received::Action(handle(90), ElementAction::Press);
    assert_eq!(fake.received(), [pressed]);

    // Two roles: there the role does it.
    let said = refused_in_drive(
        tree_with("Archive", |link| {
            (link.name, link.role) = ("Save draft".to_owned(), Role::Link);
            link.state.enabled = true;
        }),
        r#"click "Save draft""#,
    );
    assert!(said.contains("put the role in front"), "{said}");
}

#[test]
fn a_space_that_does_not_break_is_a_space() {
    let shown = tree_with("Save draft", |save| {
        save.name = "Save\u{a0}draft".to_owned()
    });
    let mut fake = fake_with(shown);
    let mut session = timed(Mode::Background, &fake);
    let ran = session.run(&mut fake, 0, &batch(r#"click "Save draft""#));
    assert_eq!(ran.unwrap().stopped, None);
    let press = Received::Action(handle(2), ElementAction::Press);
    assert_eq!(fake.received(), [press]);
}
