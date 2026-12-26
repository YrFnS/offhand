//! A control with a risk word over what a line of the real mouse names.

use super::fixtures::{fake_with, handle, run, show, tree_with};
use super::own_mouse_tests::holding;
use super::point_fixtures::{Desk, run_pictured};
use super::rejudge_tests::Moves;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::perception::{Bounds, Role};
use crate::platform::fake::Received;
use crate::platform::{Answer, InputEvent, RawElement};

/// What stops `line` in `mode` over `tree`, to which the person says yes; how
/// often they were asked, and whether a button went down.
fn ran(mode: Mode, tree: RawElement, line: &str) -> (Option<ErrorCode>, usize, bool) {
    let mut fake = fake_with(tree);
    fake.answer(Answer::Yes);
    let stopped = run(mode, &mut fake, line).stopped;
    let down = |one: &Received| matches!(one, Received::Input(InputEvent::ButtonDown(_)));
    let pressed = fake.received().iter().any(down);
    (
        stopped.map(|stop| stop.error.code),
        fake.asked().len(),
        pressed,
    )
}

/// #4, "To", with a button over its middle.
fn to(inside: &str) -> RawElement {
    holding("To", inside, (200, 115))
}

const REFUSED: (Option<ErrorCode>, usize, bool) = (Some(ErrorCode::Refused), 0, false);

#[test]
fn the_real_mouse_presses_no_risky_button_that_covers_what_is_named() {
    for mode in [Mode::Drive, Mode::Auto] {
        for line in [
            "click #4",
            "click #4 right",
            "click #4 double",
            "click #4 ctrl",
            "drag #2 #4",
            "drag #4 #2",
            "hold mouse #4",
        ] {
            assert_eq!(ran(mode, to("Delete all"), line), REFUSED, "{line}");
        }
    }
    // Nobody is asked about "Send", which the press would not reach.
    let send = || holding("Send", "Delete all", (240, 210));
    assert_eq!(ran(Mode::Drive, send(), "click #3"), REFUSED);
    assert_eq!(ran(Mode::Auto, send(), "click #3"), REFUSED);
}

/// What is let go of over it is dropped on it.
#[test]
fn a_held_button_is_taken_over_no_risky_button() {
    let (stopped, ..) = ran(Mode::Drive, to("Delete all"), "hold mouse #2\nmove #4");
    assert_eq!(stopped, Some(ErrorCode::Refused));
    // A key that is down drops nothing.
    let (stopped, ..) = ran(Mode::Drive, to("Delete all"), "hold ctrl\nmove #4");
    assert_eq!(stopped, None);
}

#[test]
fn what_is_harmless_or_presses_nothing_runs() {
    for line in ["click #4", "click #4 double", "drag #2 #4"] {
        assert_eq!(
            ran(Mode::Drive, to("Apples"), line),
            (None, 0, true),
            "{line}"
        );
    }
    let (stopped, ..) = ran(Mode::Drive, to("Delete all"), "move #4\nscroll #4 down");
    assert_eq!(stopped, None);
}

/// #4, "To", as a row that holds `inside`, all of them over its middle.
fn row(inside: RawElement) -> RawElement {
    tree_with("To", |element| {
        element.children = vec![inside];
        element.role = Role::ListItem;
    })
}

fn over(id: u64, role: Role, name: &str) -> RawElement {
    let mut one = RawElement::new(handle(id), role, name);
    one.bounds = Some(Bounds {
        x: 190,
        y: 110,
        width: 20,
        height: 10,
    });
    one
}

/// The text of a row is the row, and so is a cell that is chosen with it: a
/// press there acts on nothing else.
#[test]
fn a_part_of_the_element_itself_covers_nothing() {
    let text = over(21, Role::Text, "Please send the report");
    assert_eq!(ran(Mode::Drive, row(text), "click #4"), (None, 0, true));
    let mut cell = over(21, Role::Other, "Please send the report");
    (cell.capabilities.press, cell.capabilities.select) = (true, true);
    assert_eq!(ran(Mode::Drive, row(cell), "click #4"), (None, 0, true));
    // In a list it is an item of its own.
    let mut item = over(21, Role::ListItem, "Delete all");
    (item.capabilities.press, item.capabilities.select) = (true, true);
    let mut list = row(item);
    let to = list.children.iter_mut().find(|child| child.name == "To");
    to.unwrap().role = Role::List;
    assert_eq!(ran(Mode::Drive, list, "click #4"), REFUSED);
    let link = over(21, Role::Link, "Send the report");
    assert_eq!(ran(Mode::Drive, row(link), "click #4"), REFUSED);
}

/// The app names the text on a button in the row, not the button. What comes
/// after the row is no part of it either.
#[test]
fn the_text_of_a_button_in_the_element_is_no_part_of_it() {
    let mut button = over(21, Role::Button, "Delete");
    button.children = vec![over(22, Role::Text, "Delete")];
    for mode in [Mode::Drive, Mode::Auto] {
        assert_eq!(ran(mode, row(button.clone()), "click #4"), REFUSED);
    }
    let mut root = row(over(21, Role::Text, "Apples"));
    root.children.push(over(22, Role::Text, "Delete"));
    assert_eq!(ran(Mode::Drive, root, "click #4"), REFUSED);
}

/// The picture on a button has no name, or one of its own.
#[test]
fn the_button_around_what_is_there_is_judged_too() {
    let mut button = over(21, Role::Button, "Delete");
    button.children = vec![over(22, Role::Image, "")];
    assert_eq!(ran(Mode::Drive, row(button), "click #4"), REFUSED);
    for (around, ends) in [("Delete", Some(ErrorCode::Refused)), ("Apples", None)] {
        let mut screen = Moves::to(to("Visa"));
        show(&mut screen.fake, to("Visa"));
        screen.was_around = vec![RawElement::new(handle(23), Role::Link, around)];
        let stopped = run(Mode::Drive, &mut screen, "click #4").stopped;
        assert_eq!(stopped.map(|stop| stop.error.code), ends, "{around}");
    }
}

/// A row can say elsewhere, or even there, what a button over it says.
#[test]
fn a_button_that_says_what_the_element_says_is_judged_too() {
    let mut text = over(21, Role::Text, "Delete");
    let under = |text: &RawElement| {
        let mut screen = Moves::to(row(text.clone()));
        show(&mut screen.fake, row(text.clone()));
        screen
    };
    let mut screen = under(&text);
    screen.was_around = vec![RawElement::new(handle(23), Role::CheckBox, "Delete")];
    let stopped = run(Mode::Drive, &mut screen, "click #4").stopped;
    assert_eq!(
        stopped.map(|stop| stop.error.code),
        Some(ErrorCode::Refused)
    );

    text.bounds = text.bounds.map(|place| Bounds { x: 110, ..place });
    let mut root = row(text);
    root.children.push(over(22, Role::Text, "Delete"));
    assert_eq!(ran(Mode::Drive, root, "click #4"), REFUSED);
}

/// A list shows the buttons of a row where the pointer is.
#[test]
fn a_button_that_the_pointer_brings_up_is_not_pressed() {
    let mut desk = Desk::new();
    desk.hovered = Some(to("Delete all"));
    let stopped = run(Mode::Drive, &mut desk, "click #4").stopped;
    assert_eq!(
        stopped.map(|stop| stop.error.code),
        Some(ErrorCode::Refused)
    );
    let down = |one: &Received| matches!(one, Received::Input(InputEvent::ButtonDown(_)));
    assert!(!desk.fake.received().iter().any(down));
    // At a pixel too.
    let mut desk = Desk::new();
    desk.hovered = Some(to("Delete all"));
    let stopped = run_pictured(Mode::Drive, &mut desk, "click 600,115").stopped;
    assert_eq!(
        stopped.map(|stop| stop.error.code),
        Some(ErrorCode::Refused)
    );
    assert!(!desk.fake.received().iter().any(down));
}

/// Many an app names nothing at a point: its window shows there, and that is
/// all there is to go by, but for what the snapshot lists.
#[test]
fn an_app_that_does_not_say_what_is_there_is_still_clicked() {
    let mut desk = Desk::new();
    desk.blind = true;
    assert_eq!(run(Mode::Drive, &mut desk, "click #2").stopped, None);
    let mut desk = Desk::new();
    show(&mut desk.fake, to("Delete all"));
    desk.blind = true;
    let stopped = run(Mode::Drive, &mut desk, "click #4").stopped;
    assert_eq!(
        stopped.map(|stop| stop.error.code),
        Some(ErrorCode::Refused)
    );
}
