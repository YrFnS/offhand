//! The mouse on the agent's own desktop past the plain click: another
//! button, a double click and the wheel at a point are posted, each behind
//! the checks a plain click has.

use super::fixtures::{WINDOW, batch, fake, fake_with, handle, show, tree, tree_with};
use super::menu_tests::{menu, menu_window};
use super::own_input_tests::{observed, posted, run, untouched};
use super::point_fixtures::{Change, Desk};
use crate::actions::{Button, Direction};
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Bounds, Role};
use crate::platform::fake::FakePlatform;
use crate::platform::{Answer, Posted, RawElement};

/// The click with `button` at 140,210, or the two of a `double` one.
fn clicked(button: Button, double: bool) -> Vec<Posted> {
    let click = |double| Posted::Click {
        x: 140,
        y: 210,
        button,
        double,
    };
    let second = double.then(|| click(true));
    [click(false)].into_iter().chain(second).collect()
}

#[test]
fn each_kind_of_click_is_posted_on_an_element_and_on_a_pixel() {
    // #2 has a press action, and only a plain click is a press.
    for (kind, button, double) in [
        ("right", Button::Right, false),
        ("middle", Button::Middle, false),
        ("double", Button::Left, true),
        ("right double", Button::Right, true),
    ] {
        for on in ["#2", "540,210"] {
            let mut fake = fake();
            assert_eq!(run(&mut fake, &format!("click {on} {kind}")), None);
            assert_eq!(posted(&fake), clicked(button, double), "{on} {kind}");
            assert!(fake.received().is_empty() && fake.asked().is_empty());
        }
    }
}

#[test]
fn each_kind_of_click_is_judged_by_what_it_lands_on() {
    for line in [
        "click #3 right",
        "click #3 double",
        "click 640,210 middle",
        "click 640,210 double",
    ] {
        // "Send" matches a risk word: the person is asked first.
        let mut fake = fake();
        assert_eq!(run(&mut fake, line), Some(ErrorCode::NeedsConfirm));
        assert_eq!(fake.asked().len(), 1, "{line}");
        assert!(untouched(&fake), "{line}");
        fake.answer(Answer::Yes);
        assert_eq!(run(&mut fake, line), None, "{line}");
        let clicks = if line.ends_with("double") { 2 } else { 1 };
        assert_eq!(posted(&fake).len(), clicks, "{line}");
    }
    // "Archive" is disabled, and #7 has no place on screen.
    for line in ["click #5 right", "click 740,210 double", "click #7 double"] {
        let mut fake = fake();
        assert_eq!(run(&mut fake, line), Some(ErrorCode::Refused), "{line}");
        assert!(untouched(&fake), "{line}");
    }
}

#[test]
fn the_wheel_turns_at_a_pixel_and_an_element_scrolls_by_its_action() {
    let mut fake = fake();
    assert_eq!(run(&mut fake, "scroll 150,350 down 2"), None);
    let (direction, amount) = (Direction::Down, 2);
    let wheel = Posted::Wheel {
        x: -250,
        y: 350,
        direction,
        amount,
    };
    assert_eq!(posted(&fake), [wheel]);
    assert!(fake.received().is_empty());

    // An element with a scroll action is scrolled by it, and one without
    // is not guessed at.
    let mut fake = super::fixtures::fake();
    assert_eq!(run(&mut fake, "scroll #6 down 2"), None);
    assert_eq!((fake.received().len(), fake.posted().len()), (1, 0));
    let mut fake = super::fixtures::fake();
    let stopped = run(&mut fake, "scroll #2 down 2");
    assert_eq!(stopped, Some(ErrorCode::NeedsDrive));
    assert!(untouched(&fake));
}

#[test]
fn none_is_posted_while_the_person_is_not_shown_the_desktop() {
    for line in [
        "click #2 right",
        "click 540,210 double",
        "scroll 150,350 up",
        "drag 540,210 10,10",
    ] {
        let mut fake = fake_with(tree());
        let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
        fake.set_shown(false);
        let ran = session.run(&mut fake, number, &batch(line)).unwrap();
        let stop = ran.stopped.unwrap_or_else(|| panic!("{line} ran"));
        assert_eq!(stop.error.code, ErrorCode::Refused, "{line}");
        assert!(stop.error.message.contains("watch window"), "{stop:?}");
        assert!(untouched(&fake), "{line}");
    }
}

/// The fixture screen with `inside` as a button in the middle of the
/// element called `name`, whose place is `over`.
pub(super) fn holding(name: &str, inside: &str, (x, y): (i32, i32)) -> RawElement {
    tree_with(name, |element| {
        let mut button = RawElement::new(handle(21), Role::Button, inside);
        button.bounds = Some(Bounds {
            x: x - 10,
            y: y - 5,
            width: 20,
            height: 10,
        });
        element.capabilities.press = false;
        element.children = vec![button];
    })
}

/// An app can name the text on the button, not the button.
#[test]
fn a_press_that_would_land_on_the_text_of_another_risky_button_is_refused() {
    let mut tree = holding("To", "Delete all", (200, 115));
    let to = tree.children.iter_mut().find(|child| child.name == "To");
    let button = &mut to.unwrap().children[0];
    let mut text = RawElement::new(handle(22), Role::Text, "Delete all");
    text.bounds = button.bounds;
    button.children = vec![text];
    let mut fake = fake_with(tree);
    assert_eq!(run(&mut fake, "click #4 right"), Some(ErrorCode::Refused));
    assert!(untouched(&fake));
}

/// The button goes down on what is at the middle of the element a line
/// names, and that is what may not be a surprise to the person.
#[test]
fn a_press_that_would_land_on_another_risky_element_is_refused() {
    // #2 is "Save draft" with the button in it as #3, and #5 is "To".
    let lines = [
        "click #2",
        "click #2 right",
        "click #2 middle",
        "click #2 double",
        "drag #2 #5",
        "drag #5 #2",
    ];
    for line in lines {
        let mut fake = fake_with(holding("Save draft", "Delete all", (140, 210)));
        let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
        let ran = session.run(&mut fake, number, &batch(line)).unwrap();
        let stop = ran.stopped.unwrap_or_else(|| panic!("{line} ran"));
        assert_eq!(stop.error.code, ErrorCode::Refused, "{line}");
        let said = "button \"Delete all\", which matches the risk word `delete`, is at the middle";
        assert!(stop.error.message.starts_with(said), "{}", stop.error);
        assert!(untouched(&fake) && fake.asked().is_empty(), "{line}");

        // Any other element there is a part of what the line names.
        let mut fake = fake_with(holding("Save draft", "Apples", (140, 210)));
        assert_eq!(run(&mut fake, line), None, "{line}");
    }
    // Nothing says what is there: it may be anything.
    let mut fake = fake_with(holding("Save draft", "Apples", (140, 210)));
    fake.set_covers(&[Bounds {
        x: 130,
        y: 200,
        width: 20,
        height: 20,
    }]);
    let refused = stops(&mut fake, "click #2 double");
    assert_eq!(refused.code, ErrorCode::Refused);
    let said = "another window shows over the middle of #2";
    assert!(refused.message.starts_with(said), "{refused}");
    assert!(untouched(&fake));
}

/// What stops `line`, which must not run whole.
fn stops(fake: &mut FakePlatform, line: &str) -> Error {
    let (mut session, number) = observed(Mode::Background, Desktop::Own, fake);
    let ran = session.run(fake, number, &batch(line)).unwrap();
    ran.stopped.unwrap_or_else(|| panic!("{line} ran")).error
}

/// "Send" is a risk word, and so is the "Delete all" in the middle of it: a
/// yes to the first would not cover the second.
#[test]
fn nobody_is_asked_about_a_press_that_would_land_on_another_risky_element() {
    for line in ["click #3 right", "click #3", "drag #3 #2", "drag #2 #3"] {
        let mut fake = fake_with(holding("Send", "Delete all", (240, 210)));
        fake.answer(Answer::Yes);
        let refused = stops(&mut fake, line);
        assert_eq!(refused.code, ErrorCode::Refused, "{line}: {refused}");
        assert!(refused.message.starts_with("button \"Delete all\""));
        assert!(untouched(&fake) && fake.asked().is_empty(), "{line}");
    }
    // A press by the element's own action lands on the element.
    let mut fake = fake_with(tree_with("Send", |send| {
        send.children = holding("Send", "Delete all", (240, 210)).children;
    }));
    fake.answer(Answer::Yes);
    assert_eq!(run(&mut fake, "click #3"), None);
    assert_eq!((fake.asked().len(), fake.received().len()), (1, 1));
}

/// What a field says is not what it does.
#[test]
fn the_text_a_field_holds_does_not_stop_a_click_on_the_field() {
    let field = |role| {
        tree_with("To", |to| {
            let mut text = RawElement::new(handle(21), role, "Please send it today");
            text.bounds = to.bounds;
            to.children = vec![text];
        })
    };
    let middle = "click #4 right";
    assert_eq!(run(&mut fake_with(field(Role::Text)), middle), None);
    let refused = stops(&mut fake_with(field(Role::Link)), middle);
    assert!(
        refused.message.starts_with("link \"Please send"),
        "{refused}"
    );
}

#[test]
fn what_took_the_place_while_the_question_was_open_is_not_pressed() {
    // "Send" by its number, and at a pixel.
    for (line, covered_as) in [
        ("click #3 right", ErrorCode::Refused),
        ("click #3 double", ErrorCode::Refused),
        ("drag #3 #2", ErrorCode::Refused),
        ("click 640,210 right", ErrorCode::StaleRef),
        ("click 640,210 double", ErrorCode::StaleRef),
        ("drag 540,210 640,210", ErrorCode::StaleRef),
    ] {
        // The same button all along: a yes runs the line.
        let ask = |next: Option<RawElement>| {
            let mut desk = Desk::new();
            let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut desk.fake);
            desk.next = next;
            desk.fake.answer(Answer::Yes);
            let ran = session.run(&mut desk, number, &batch(line)).unwrap();
            assert_eq!(desk.fake.asked().len(), 1, "{line}");
            let code = ran.stopped.map(|stop| stop.error.code);
            assert_eq!(code.is_some(), untouched(&desk.fake), "{line}");
            code
        };
        assert_eq!(ask(None), None, "{line}");
        let renamed = tree_with("Send", |send| send.name = "Delete all".to_owned());
        assert_eq!(ask(Some(renamed)), Some(ErrorCode::StaleRef), "{line}");
        // "Send" as it was, with another button over its middle.
        let covered = holding("Send", "Delete all", (240, 210));
        assert_eq!(ask(Some(covered)), Some(covered_as), "{line}");
    }
}

/// An app can take its time to say what is at a point.
#[test]
fn what_changes_while_the_app_says_what_is_there_stops_the_press() {
    let hides = |fake: &mut FakePlatform| fake.set_shown(false);
    let opens = |fake: &mut FakePlatform| {
        fake.set_menu(WINDOW, menu_window(), menu());
    };
    let changes: [(Change, &str); 2] = [(hides, "watch window"), (opens, "a menu is open")];
    for (meanwhile, why) in changes {
        for line in ["click #2 right", "click #2 double", "drag #2 #4"] {
            let mut desk = Desk::new();
            let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut desk.fake);
            desk.meanwhile = Some(meanwhile);
            let ran = session.run(&mut desk, number, &batch(line)).unwrap();
            let stop = ran.stopped.unwrap_or_else(|| panic!("{line} ran"));
            assert_eq!(stop.error.code, ErrorCode::Refused, "{line}");
            assert!(stop.error.message.contains(why), "{line}: {}", stop.error);
            assert!(untouched(&desk.fake), "{line}");
        }
    }
}

/// The first click can put something else under the pointer.
#[test]
fn the_second_press_of_a_double_click_is_judged_by_what_it_lands_on() {
    // "Save draft" by its number, which offers a press, and at a pixel.
    for line in ["click #2 double", "click 540,210 double"] {
        let run = |answers: Change| {
            let mut desk = Desk::new();
            let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut desk.fake);
            desk.answers = Some(answers);
            let ran = session.run(&mut desk, number, &batch(line)).unwrap();
            assert!(desk.fake.asked().is_empty(), "{line}");
            (ran.stopped.map(|stop| stop.error), posted(&desk.fake))
        };
        let (stopped, posts) = run(|fake| {
            show(fake, holding("Save draft", "Delete all", (140, 210)));
        });
        let error = stopped.unwrap_or_else(|| panic!("{line} ran"));
        assert_eq!(error.code, ErrorCode::Refused, "{line}: {error}");
        let said = "the first 1 of the 2 clicks were posted, and then: button \"Delete all\"";
        assert!(error.message.starts_with(said), "{line}: {error}");
        assert_eq!(posts, clicked(Button::Left, false), "{line}");

        // So does a watch window that closed, and no harmless element.
        let (stopped, posts) = run(|fake| fake.set_shown(false));
        assert!(stopped.is_some() && posts.len() == 1, "{line}");
        let (stopped, posts) = run(|fake| {
            show(fake, holding("Save draft", "Apples", (140, 210)));
        });
        assert_eq!((stopped, posts), (None, clicked(Button::Left, true)));
    }
}

/// On the person's desktop only drive mode has a mouse.
#[test]
fn none_of_it_is_there_on_the_persons_desktop() {
    for line in [
        "click #2 right",
        "click #2 middle",
        "click #2 double",
        "click 540,210 right",
        "click 540,210 double",
        "scroll 150,350 down 2",
        "drag #2 #4",
        "drag 540,210 10,10",
        r#"click "Save draft" double"#,
        r#"drag "Save draft" "To""#,
    ] {
        let mut fake = fake();
        let (mut session, number) = observed(Mode::Background, Desktop::Person, &mut fake);
        // Shown or not: that desktop is the other one.
        fake.set_shown(true);
        let ran = session.run(&mut fake, number, &batch(line)).unwrap();
        let code = ran.stopped.map(|stop| stop.error.code);
        assert_eq!(code, Some(ErrorCode::NeedsDrive), "{line}");
        assert!(untouched(&fake) && fake.asked().is_empty(), "{line}");
    }
}

/// An element that was renamed to a risky one since it was observed is
/// judged as it is when the line runs, whichever button is clicked.
#[test]
fn what_an_element_has_become_is_what_the_person_is_asked_about() {
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
    let renamed = tree_with("Save draft", |save| save.name = "Delete draft".to_owned());
    show(&mut fake, renamed);
    let ran = session.run(&mut fake, number, &batch("click #2 double"));
    let code = ran.unwrap().stopped.map(|stop| stop.error.code);
    assert!(
        matches!(code, Some(ErrorCode::NeedsConfirm | ErrorCode::StaleRef)),
        "{code:?}"
    );
    assert!(FakePlatform::posted(&fake).is_empty());
}
