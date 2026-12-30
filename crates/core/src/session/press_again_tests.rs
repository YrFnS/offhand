//! What a drive line presses after its first press is judged on what that one
//! left: after a typed space or line break, and in a double click.

use std::time::Duration;

use super::fixtures::{node, run, show, stop_code, tree, tree_focused_on, tree_with};
use super::rejudge_tests::{Moves, go, plain_next};
use super::repeat_tests::waited_on;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::perception::{Capabilities, Role};
use crate::platform::fake::Received;
use crate::platform::{Answer, InputEvent, RawElement};

/// "Save draft" has the keyboard, and the first press leads to `next`.
fn from_a_button(next: RawElement) -> Moves {
    let mut screen = Moves::to(next);
    show(&mut screen.fake, tree_focused_on("Save draft"));
    screen
}

#[test]
fn a_typed_space_on_a_button_is_a_press_the_next_character_is_judged_after() {
    for (line, count) in [
        (r#"type "  ""#, "the first 1 of the 2 characters"),
        (r#"type "a  ""#, "the first 2 of the 3 characters"),
        (r#"type " a b""#, "the first 1 of the 4 characters"),
    ] {
        let mut screen = from_a_button(tree_focused_on("Send"));
        let stop = run(Mode::Drive, &mut screen, line).stopped.expect(line);
        assert_eq!(stop.error.code, ErrorCode::NeedsConfirm, "{line}");
        assert!(stop.error.message.contains(count), "{}", stop.error);
        assert_eq!(screen.fake.asked().len(), 1, "{line}");
    }
    // It can lead to a password field too, where any character asks.
    let mut screen = from_a_button(tree_focused_on("Password"));
    assert_eq!(
        go(&mut screen, r#"type " a""#),
        Some(ErrorCode::NeedsConfirm)
    );
    // And a dry run does not say it would run unasked.
    let mut screen = from_a_button(plain_next());
    let dry = run(Mode::DryRun, &mut screen, r#"type "  ""#).stopped;
    assert_eq!(dry.unwrap().error.code, ErrorCode::NeedsConfirm);
}

#[test]
fn an_app_gets_time_to_answer_a_typed_press_and_a_space_in_a_text_is_none() {
    let one = Duration::from_millis(300);
    let to = || Moves::to(plain_next());
    assert_eq!(waited_on(&mut to(), r#"type "a b  c""#), Duration::ZERO);
    assert_eq!(waited_on(&mut to(), r#"type "a\tb c""#), Duration::ZERO);
    assert_eq!(waited_on(&mut to(), r#"type "a\nb c\n\nd""#), one * 3);
    assert_eq!(waited_on(&mut to(), r#"type "a\rb""#), one);
    let mut on_button = from_a_button(plain_next());
    assert_eq!(waited_on(&mut on_button, r#"type " a b c""#), one);
    // An Enter before a Tab is answered before what the Tab reached is judged.
    let mut screen = to();
    assert_eq!(waited_on(&mut screen, "key enter tab enter"), one);
}

/// "Save draft" becomes what `change` makes of it at the first click.
fn clicked(change: impl FnOnce(&mut RawElement)) -> Moves {
    let mut screen = Moves::to(tree_with("Save draft", change));
    screen.on_click = true;
    screen
}

/// What `line` ends with on `screen`, and how often it pressed the mouse.
fn clicks(screen: &mut Moves, line: &str) -> (Option<ErrorCode>, usize) {
    let stopped = run(Mode::Drive, screen, line).stopped;
    assert!(screen.fake.asked().is_empty(), "{line}");
    if let Some(stop) = &stopped {
        let said = "the first 1 of the 2 clicks were posted";
        assert!(stop.error.message.contains(said), "{}", stop.error);
    }
    let down = |one: &&Received| matches!(one, Received::Input(InputEvent::ButtonDown(_)));
    let downs = screen.fake.received().iter().filter(down).count();
    (stopped.map(|stop| stop.error.code), downs)
}

fn named(name: &str) -> impl FnOnce(&mut RawElement) {
    move |save| name.clone_into(&mut save.name)
}

const DOUBLE: &str = "click #2 double";
const REFUSED: (Option<ErrorCode>, usize) = (Some(ErrorCode::Refused), 1);
const BOTH: (Option<ErrorCode>, usize) = (None, 2);

#[test]
fn the_second_press_of_a_double_click_is_judged_by_what_the_first_put_there() {
    for line in [DOUBLE, "click #2 double shift", "click #2 right double"] {
        let mut screen = clicked(named("Delete all"));
        assert_eq!(clicks(&mut screen, line), REFUSED, "{line}");
        let mut screen = clicked(named("Apples"));
        assert_eq!(clicks(&mut screen, line), BOTH, "{line}");
    }
    let mut screen = clicked(named("Delete all"));
    assert_eq!(clicks(&mut screen, "click #2"), (None, 1));
}

#[test]
fn a_platform_that_says_what_is_there_only_before_or_after_is_not_trusted() {
    for (blind, name, ends) in [
        ((true, false), "Delete all", REFUSED),
        ((true, false), "Apples", BOTH),
        ((false, true), "Apples", REFUSED),
        // Neither: the element says itself what it is.
        ((true, true), "Delete all", REFUSED),
        ((true, true), "Apples", BOTH),
    ] {
        let mut screen = clicked(named(name));
        screen.blind = blind;
        assert_eq!(clicks(&mut screen, DOUBLE), ends, "{blind:?} {name}");
    }
    let place = |x: i32, width: u32| {
        move |save: &mut RawElement| {
            let bounds = save.bounds.as_mut().unwrap();
            (bounds.x, bounds.width) = (x, width);
        }
    };
    let (mut grown, mut away) = (clicked(place(100, 90)), clicked(place(400, 80)));
    (grown.blind, away.blind) = ((true, true), (true, true));
    assert_eq!(clicks(&mut grown, DOUBLE), BOTH);
    assert_eq!(clicks(&mut away, DOUBLE), (Some(ErrorCode::StaleRef), 1));
}

#[test]
fn what_was_there_all_along_gets_both_presses() {
    // A row with a part that a risk word names, which was judged as the row.
    let part = node(20, Role::Text, "Send", Some((130, 205, 20, 10)));
    let root = tree_with("Save draft", |save| save.children.push(part));
    let mut screen = Moves::to(root.clone());
    show(&mut screen.fake, root);
    screen.on_click = true;
    assert_eq!(clicks(&mut screen, DOUBLE), BOTH);
}

#[test]
fn the_link_around_what_is_there_is_judged_too() {
    // A picture "Visa" in a link, where "Save draft" was.
    for (link, ends) in [("Delete all", REFUSED), ("Apples", BOTH)] {
        let mut screen = clicked(named("Visa"));
        screen.around = vec![node(21, Role::Link, link, None)];
        assert_eq!(clicks(&mut screen, DOUBLE), ends, "{link}");
    }
}

#[test]
fn a_region_that_was_around_it_all_along_stops_no_press() {
    let region = || vec![node(21, Role::Group, "Delete all", None)];
    let mut screen = clicked(named("Visa"));
    (screen.was_around, screen.around) = (region(), region());
    assert_eq!(clicks(&mut screen, DOUBLE), BOTH);
}

#[test]
fn what_is_new_is_told_from_what_was_around_the_old() {
    let (region, link, row) = (Role::Group, Role::Link, Role::ListItem);
    let all = |all: &[(Role, &str)], identity| -> Vec<RawElement> {
        let one = |&(role, name): &(Role, &str)| {
            let mut one = node(21, role, name, None);
            one.identity = identity;
            one
        };
        all.iter().map(one).collect()
    };
    let turns = |was: &[(Role, &str)], first: &str, now: &[(Role, &str)], ids: [_; 2]| {
        let mut screen = clicked(named(first));
        (screen.was_around, screen.around) = (all(was, ids[0]), all(now, ids[1]));
        clicks(&mut screen, DOUBLE)
    };
    let same = [Some(7), Some(7)];
    let ends = |was: &[_], first: &str, now: &[_]| turns(was, first, now, same);
    // The button itself, and one around a picture, in a region of its name.
    let account = (region, "Delete account");
    assert_eq!(ends(&[account], "Delete account", &[account]), REFUSED);
    let button = (Role::Button, "Delete account");
    assert_eq!(ends(&[account], "Bin", &[button, account]), REFUSED);
    let two = turns(&[account], "Bin", &[account, account], [Some(7), Some(8)]);
    assert_eq!(two, REFUSED);
    // What is left is a part with no name of the link that was around it.
    let send = (link, "Send");
    assert_eq!(ends(&[send], "", &[send]), REFUSED);
    assert_eq!(ends(&[account], "", &[account]), BOTH);
    // A row that was read says so in its name, and a link that changed is new.
    let (unread, read) = ("Unread, Bob, send it", "Bob, send it");
    assert_eq!(ends(&[(row, unread)], "Bob", &[(row, read)]), BOTH);
    assert_eq!(ends(&[(row, "Bob")], "Bob", &[(row, read)]), REFUSED);
    for one in [link, Role::Button, Role::MenuItem] {
        assert_eq!(ends(&[(one, unread)], "Bob", &[(one, read)]), REFUSED);
    }
    assert_eq!(ends(&[(region, unread)], "Bob", &[(row, read)]), REFUSED);
    // Another row that moved up is not the one that was read, and where nothing
    // tells which row it is, it may be another.
    let (log, money) = ([(row, "Send log")], [(row, "Send money to Eve")]);
    for ids in [[Some(7), Some(8)], [None, None]] {
        assert_eq!(turns(&log, "", &money, ids), REFUSED);
        assert_eq!(turns(&log, "Visa", &money, ids), REFUSED);
        assert_eq!(turns(&log, "Visa", &log, ids), BOTH);
    }
}

#[test]
fn an_element_that_went_away_is_stale_only_where_nothing_has_a_name() {
    let away = |name: &str| {
        let mut next = tree_with("Save draft", |save| save.bounds = None);
        next.children
            .push(node(20, Role::Text, name, Some((100, 200, 80, 20))));
        let mut screen = Moves::to(next);
        screen.on_click = true;
        screen
    };
    assert_eq!(clicks(&mut away("Apples"), DOUBLE), BOTH);
    // It had no name before, and what is there now has none.
    let mut screen = away("");
    let unnamed = |save: &mut RawElement| save.name.clear();
    show(&mut screen.fake, tree_with("Save draft", unnamed));
    assert_eq!(clicks(&mut screen, DOUBLE), (Some(ErrorCode::StaleRef), 1));
}

#[test]
fn an_app_gets_time_to_answer_the_first_click_and_a_slow_look_is_part_of_it() {
    let mut screen = clicked(named("Apples"));
    let time = waited_on(&mut screen, DOUBLE);
    assert_eq!(time, Duration::from_millis(200));
    let mut screen = clicked(named("Apples"));
    screen.slow = Duration::from_millis(200);
    let time = waited_on(&mut screen, DOUBLE);
    assert!(
        !time.is_zero() && time <= Duration::from_millis(150),
        "{time:?}"
    );
    // And so is a press that takes its time to post: the two presses stay
    // as close for the app as they were.
    let mut screen = clicked(named("Apples"));
    (screen.slow, screen.held) = (Duration::from_millis(200), Duration::from_millis(100));
    let time = waited_on(&mut screen, DOUBLE);
    assert!(time <= Duration::from_millis(50), "{time:?}");
    // A fast look leaves the whole wait beside a press that takes that long.
    let mut screen = clicked(named("Apples"));
    screen.held = Duration::from_millis(100);
    assert_eq!(waited_on(&mut screen, DOUBLE), Duration::from_millis(200));
}

#[test]
fn an_element_whose_part_has_no_name_says_itself_what_it_became() {
    // The look ends at a nameless part in the middle of it, before and after.
    let with_part = |mut root: RawElement| {
        root.children
            .push(node(20, Role::Text, "", Some((130, 205, 20, 10))));
        root
    };
    for (name, ends) in [("Delete all", REFUSED), ("Apples", BOTH)] {
        let next = tree_with("Save draft", named(name));
        let mut screen = Moves::to(with_part(next));
        show(&mut screen.fake, with_part(tree()));
        screen.on_click = true;
        assert_eq!(clicks(&mut screen, DOUBLE), ends, "{name}");
    }
}

/// The window with an element of `role` called `name` on the keyboard.
fn on(role: Role, name: &str) -> RawElement {
    tree_with("To", |to| {
        (to.role, to.name) = (role, name.to_owned());
        to.capabilities = Capabilities::default();
    })
}

#[test]
fn a_space_on_a_closed_list_is_a_press() {
    for (role, code) in [
        (Role::ComboBox, Some(ErrorCode::NeedsConfirm)),
        (Role::Other, Some(ErrorCode::NeedsConfirm)),
        (Role::TextField, None),
        (Role::Document, None),
    ] {
        for mode in [Mode::DryRun, Mode::Drive] {
            let mut screen = Moves::to(tree_focused_on("Send"));
            show(&mut screen.fake, on(role, "Apples"));
            let ran = run(mode, &mut screen, r#"type "  ""#);
            assert_eq!(stop_code(&ran), code, "{role:?} {mode:?}");
        }
    }
}

#[test]
fn one_yes_covers_the_words_typed_into_one_element_and_no_other() {
    let line = r#"type "one two three""#;
    let message = || on(Role::Other, "Send a message");
    let mut screen = Moves::to(message());
    show(&mut screen.fake, message());
    screen.fake.answer(Answer::Yes);
    assert_eq!(go(&mut screen, line), None);
    assert_eq!(screen.fake.asked().len(), 1);

    let mut screen = Moves::to(tree_focused_on("Send"));
    show(&mut screen.fake, message());
    screen.fake.answer(Answer::Yes);
    assert_eq!(go(&mut screen, line), Some(ErrorCode::NeedsConfirm));
    assert_eq!(screen.fake.asked().len(), 2);
}

#[test]
fn one_yes_covers_no_second_button_and_nothing_after_a_line_break() {
    for (role, line, asked) in [
        (Role::Button, r#"type "  ""#, 2),
        (Role::Other, r#"type "a b""#, 1),
        (Role::Other, r#"type "a\nb c""#, 2),
    ] {
        let mut screen = Moves::to(on(role, "Send"));
        show(&mut screen.fake, on(role, "Send"));
        screen.fake.answer(Answer::Yes);
        go(&mut screen, line);
        assert_eq!(screen.fake.asked().len(), asked, "{role:?} {line}");
    }
    // Nor of anything else that offers a press, as a part of a page can.
    let part = || {
        let mut root = on(Role::Group, "Send");
        let part = root.children.iter_mut().find(|one| one.role == Role::Group);
        part.unwrap().capabilities.press = true;
        root
    };
    let mut screen = Moves::to(part());
    show(&mut screen.fake, part());
    screen.fake.answer(Answer::Yes);
    go(&mut screen, r#"type "  ""#);
    assert_eq!(screen.fake.asked().len(), 2);
    // A box that grew with its text is the same one.
    let mut grown = on(Role::Other, "Send");
    let to = grown
        .children
        .iter_mut()
        .find(|one| one.name == "Send" && one.state.focused);
    to.unwrap().bounds.as_mut().unwrap().height += 20;
    let mut screen = Moves::to(grown);
    show(&mut screen.fake, on(Role::Other, "Send"));
    screen.fake.answer(Answer::Yes);
    assert_eq!(go(&mut screen, r#"type "a b""#), None);
}

#[test]
fn a_box_that_takes_typing_is_a_text_whatever_its_role() {
    let mut root = on(Role::Group, "Apples");
    let named = root.children.iter_mut().find(|one| one.name == "Apples");
    named.unwrap().capabilities.typed = true;
    let mut screen = Moves::to(tree_focused_on("Send"));
    show(&mut screen.fake, root);
    assert_eq!(go(&mut screen, r#"type "  ""#), None);
}
