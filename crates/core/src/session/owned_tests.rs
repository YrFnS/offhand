//! A session and the windows its window owns: a dialog is read with the
//! window, a line on one of its elements passes the checks every line
//! passes, and what is posted for it goes to the dialog and nowhere else.

use super::fixtures::{WINDOW, batch, fake, handle, show, stop_code, tree, window};
use super::own_input_tests::{observed, untouched};
use crate::actions::Button;
use crate::config::Limits;
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::perception::{Bounds, Filter, Role, Snapshot};
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{
    Answer, ElementAction, InputEvent, Posted, RawElement, Window, WindowHandle,
};

pub(super) const DIALOG: WindowHandle = WindowHandle(8);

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

/// A dialog of the fixture window, half outside it, at 700,500:
///
/// ```text
/// #1 window  "Confirm"
/// #2 text    "Delete the draft?"
/// #3 button  "Delete"   no action       middle 750,650
/// #4 button  "Cancel"   press           middle 850,650
/// #5 field   "Reason"   focus, set      middle 850,575
/// ```
///
/// With it open the fixture window's own elements are #6 to #13.
pub(super) fn dialog() -> RawElement {
    let delete = node(22, Role::Button, "Delete", (700, 640, 100, 20));
    let mut cancel = node(23, Role::Button, "Cancel", (800, 640, 100, 20));
    cancel.capabilities.press = true;
    let mut reason = node(24, Role::TextField, "Reason", (750, 560, 200, 30));
    (reason.capabilities.focus, reason.capabilities.set_value) = (true, true);
    let question = node(21, Role::Text, "Delete the draft?", (710, 510, 200, 20));
    let mut root = node(20, Role::Window, "Confirm", (700, 500, 300, 200));
    root.children = vec![question, delete, cancel, reason];
    root
}

pub(super) fn dialog_window() -> Window {
    Window {
        handle: DIALOG,
        title: "Confirm".to_owned(),
        bounds: dialog().bounds.unwrap(),
        focused: false,
        ..window()
    }
}

/// The fixture screen with `dialog()` open in front of its window.
fn with_dialog() -> FakePlatform {
    let mut fake = fake();
    fake.set_owned(WINDOW, dialog_window(), dialog());
    fake
}

/// Observes on the agent's own desktop, lets `change` happen to the
/// screen, then runs `lines` in background mode.
fn run_after(
    fake: &mut FakePlatform,
    change: impl FnOnce(&mut FakePlatform),
    lines: &str,
) -> Option<ErrorCode> {
    let (mut session, number) = observed(Mode::Background, Desktop::Own, fake);
    change(fake);
    stop_code(&session.run(fake, number, &batch(lines)).unwrap())
}

fn run(fake: &mut FakePlatform, lines: &str) -> Option<ErrorCode> {
    run_after(fake, |_| {}, lines)
}

#[test]
fn a_dialog_is_listed_first_under_its_line_and_the_numbers_go_on() {
    let mut fake = with_dialog();
    let (mut session, _) = observed(Mode::Background, Desktop::Own, &mut fake);
    let (_, snapshot) = session.observe(&mut fake).unwrap();
    assert_eq!(snapshot.elements().len(), 13);
    let view = snapshot.view(&Filter::default(), &Limits::default());
    let text = view.unwrap().to_text();
    let first = "dialog in front of the window:\n#1 window \"Confirm\"\n #2 text \"Delete the \
                 draft?\"\n #3 button \"Delete\"\n #4 button \"Cancel\" click\n #5 field \
                 \"Reason\" set focus\nthe window behind it:\n#6 window \"Mail\"\n #7 button \
                 \"Save draft\" click\n";
    assert!(text.starts_with(first), "{text}");
    assert_eq!(snapshot.owned(5), Some((DIALOG, WINDOW)));
    assert_eq!(snapshot.owned(6), None);
}

#[test]
fn with_none_open_the_snapshot_is_what_it_was() {
    let mut fake = fake();
    let (mut session, _) = observed(Mode::Background, Desktop::Own, &mut fake);
    let (_, snapshot) = session.observe(&mut fake).unwrap();
    assert_eq!(snapshot, &Snapshot::from_tree(tree()));

    // A dialog that closed leaves the snapshot as it was, too.
    let mut fake = with_dialog();
    fake.close(DIALOG);
    let (_, snapshot) = session.observe(&mut fake).unwrap();
    assert_eq!(snapshot, &Snapshot::from_tree(tree()));
}

#[test]
fn a_window_the_sessions_window_does_not_own_is_never_listed() {
    let mut fake = fake();
    // Another app's window, and a dialog of that one.
    let other = Window {
        handle: WindowHandle(9),
        ..window()
    };
    fake.set_window(other, node(90, Role::Window, "Other", (0, 0, 10, 10)));
    fake.set_owned(WindowHandle(9), dialog_window(), dialog());
    let (mut session, _) = observed(Mode::Background, Desktop::Own, &mut fake);
    let (_, snapshot) = session.observe(&mut fake).unwrap();
    assert_eq!(snapshot, &Snapshot::from_tree(tree()));
}

#[test]
fn the_cut_keeps_the_dialog() {
    let mut fake = with_dialog();
    let mut root = tree();
    let row = |at: u64| RawElement::new(handle(1000 + at), Role::Text, "row");
    root.children.extend((0..600).map(row));
    show(&mut fake, root);
    let (mut session, _) = observed(Mode::Background, Desktop::Own, &mut fake);
    let (_, snapshot) = session.observe(&mut fake).unwrap();
    let view = snapshot.view(&Filter::default(), &Limits::default());
    let text = view.unwrap().to_text();
    assert!(text.contains(" #5 field \"Reason\" set focus\nthe window behind it:\n#6 window"));
    // The rows have no place on screen, so they are what is left out.
    assert!(
        text.contains("\n12 of 613 elements shown, the rest are outside the visible part"),
        "{text}"
    );
}

#[test]
fn a_click_on_a_dialogs_button_is_judged_and_posted_to_the_dialog() {
    // "Delete" matches a risk word: the line waits for the person's yes.
    let mut fake = with_dialog();
    assert_eq!(run(&mut fake, "click #3"), Some(ErrorCode::NeedsConfirm));
    assert_eq!(fake.asked().len(), 1);
    assert!(untouched(&fake));

    // With it, the click is posted at the button's middle, to the dialog.
    let mut fake = with_dialog();
    fake.answer(Answer::Yes);
    assert_eq!(run(&mut fake, "click #3"), None);
    let click = Posted::Click { x: 750, y: 650 };
    assert_eq!(fake.posted(), [(DIALOG, click)]);

    // A button with a press action is pressed, unasked: nothing is posted.
    let mut fake = with_dialog();
    assert_eq!(run(&mut fake, "click #4"), None);
    let press = Received::Action(handle(23), ElementAction::Press);
    assert_eq!(fake.received(), [press]);
    assert!(fake.posted().is_empty() && fake.asked().is_empty());

    // Nothing is posted while the person is not shown that desktop.
    let mut fake = with_dialog();
    fake.answer(Answer::Yes);
    let unseen = |fake: &mut FakePlatform| fake.set_shown(false);
    assert_eq!(
        run_after(&mut fake, unseen, "click #3"),
        Some(ErrorCode::Refused)
    );
    assert!(untouched(&fake));
}

#[test]
fn text_and_keys_for_a_dialogs_field_go_to_the_dialog() {
    let mut fake = with_dialog();
    assert_eq!(run(&mut fake, "focus #5\ntype \"late\"\nkey tab"), None);
    let windows: Vec<WindowHandle> = fake.posted().iter().map(|(window, _)| *window).collect();
    assert_eq!(windows, [DIALOG, DIALOG]);
    let (to, text) = (handle(24), "late".to_owned());
    assert_eq!(fake.posted()[0].1, Posted::Text { to, text });

    // And those for a field of the window itself still go to the window.
    let mut fake = with_dialog();
    assert_eq!(run(&mut fake, "focus #9\ntype \"sam\""), None);
    assert_eq!(fake.posted()[0].0, WINDOW);
}

#[test]
fn an_element_of_a_window_no_longer_owned_is_stale_and_nothing_is_posted() {
    let closes = |fake: &mut FakePlatform| fake.close(DIALOG);
    // Still there, and a window of its own now: no window of the session.
    let leaves = |fake: &mut FakePlatform| fake.disown(DIALOG);
    // Another window owns it now.
    let moves = |fake: &mut FakePlatform| {
        fake.set_owned(WindowHandle(9), dialog_window(), dialog());
    };
    for lines in [
        "click #3",
        "click #4",
        "focus #5\ntype \"late\"",
        "set #5 \"late\"",
    ] {
        let mut fake = with_dialog();
        fake.answer(Answer::Yes);
        assert_eq!(
            run_after(&mut fake, closes, lines),
            Some(ErrorCode::StaleRef)
        );
        assert!(untouched(&fake), "{lines}");

        let mut fake = with_dialog();
        fake.answer(Answer::Yes);
        assert_eq!(
            run_after(&mut fake, leaves, lines),
            Some(ErrorCode::StaleRef)
        );
        assert!(untouched(&fake), "{lines}");

        let mut fake = with_dialog();
        fake.answer(Answer::Yes);
        assert_eq!(
            run_after(&mut fake, moves, lines),
            Some(ErrorCode::StaleRef)
        );
        assert!(untouched(&fake) && fake.asked().is_empty(), "{lines}");
    }
}

/// Runs `lines` in drive mode on the person's desktop.
fn drive(fake: &mut FakePlatform, lines: &str) -> Option<ErrorCode> {
    let (mut session, number) = observed(Mode::Drive, Desktop::Person, fake);
    stop_code(&session.run(fake, number, &batch(lines)).unwrap())
}

#[test]
fn drive_mode_holds_a_click_on_a_dialogs_element_to_the_dialog() {
    // The session's window is the one listed in front while its dialog
    // has the keyboard, and "Cancel" lies outside it, inside the dialog.
    let mut fake = with_dialog();
    assert_eq!(drive(&mut fake, "click #4"), None);
    let moved = Received::Input(InputEvent::PointerMove { x: 850, y: 650 });
    let down = Received::Input(InputEvent::ButtonDown(Button::Left));
    assert_eq!(fake.received()[..2], [moved, down]);

    // An element the dialog's rectangle does not hold gets no pointer.
    let mut fake = with_dialog();
    let small = Window {
        bounds: Bounds {
            x: 700,
            y: 500,
            width: 100,
            height: 100,
        },
        ..dialog_window()
    };
    fake.set_owned(WINDOW, small, dialog());
    assert_eq!(drive(&mut fake, "click #4"), Some(ErrorCode::Refused));
    assert!(fake.received().is_empty());

    // Nor one where another window is on top of the dialog.
    let mut fake = with_dialog();
    fake.set_covers(&[Bounds {
        x: 800,
        y: 600,
        width: 100,
        height: 100,
    }]);
    assert_eq!(drive(&mut fake, "click #4"), Some(ErrorCode::Refused));
    assert!(fake.received().is_empty());

    // Nor does an element of the window that the dialog covers: the click
    // would land on the dialog. "Save draft" is at 140,210.
    let mut fake = with_dialog();
    assert_eq!(drive(&mut fake, "click #7"), None);
    let mut fake = with_dialog();
    fake.set_covers(&[Bounds {
        x: 100,
        y: 200,
        width: 100,
        height: 100,
    }]);
    assert_eq!(drive(&mut fake, "click #7"), Some(ErrorCode::Refused));
    assert!(fake.received().is_empty());

    // And none once the session's window is not the one in front.
    let mut fake = with_dialog();
    let behind = Window {
        focused: false,
        ..window()
    };
    fake.set_window(behind, tree());
    assert_eq!(drive(&mut fake, "click #4"), Some(ErrorCode::Refused));
    assert!(fake.received().is_empty());
}
