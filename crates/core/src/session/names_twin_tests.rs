//! Which element a line reaches when another one looks like it: rows that
//! swap places, a disabled twin, the end of a drag, and an element that is
//! another one by the time the person at the machine has answered.

use super::confirm_tests::run_as_the_screen_becomes;
use super::fixtures::{batch, fake, fake_with, handle, run, show, stop_code, tree, tree_with};
use super::names_tests::{millis, timed};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::Role;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{ElementAction, RawElement};

/// A row that shows `fruit`, with a button "Open". Its field and its button
/// have the handles that `row` gives, and what the OS tells them by is
/// `told`, when it says.
fn row(row: u64, fruit: &str, told: Option<u64>) -> RawElement {
    let mut field = tree().children[2].clone();
    field.name = "Fruit".to_owned();
    field.value = Some(fruit.to_owned());
    let mut open = tree().children[0].clone();
    open.name = "Open".to_owned();
    let mut root = RawElement::new(handle(row), Role::Group, "");
    for (at, mut child) in (1..).zip([field, open]) {
        child.handle = handle(row + at);
        child.identity = told.map(|told| told + at);
        root.children.push(child);
    }
    root
}

/// `tree()` with two rows at its end: #9 is the first, with its button #11,
/// and #12 the second, with its button #14.
fn rows(rows: [RawElement; 2]) -> RawElement {
    let mut root = tree();
    root.children.extend(rows);
    root
}

fn pressed(id: u64) -> Received {
    Received::Action(handle(id), ElementAction::Press)
}

/// Shows `before`, then `now`, and runs a line that reads the window again
/// and one for the number `id`: what the second stopped with, and what
/// reached the platform after the first.
fn number_after_a_name(
    before: RawElement,
    now: RawElement,
    id: u32,
) -> (Option<ErrorCode>, Vec<Received>) {
    let mut fake = fake_with(before);
    let mut session = timed(Mode::Background, &fake);
    let number = session.observe(&mut fake).unwrap().0;
    show(&mut fake, now);
    let lines = batch(&format!("click \"Save draft\"\nclick #{id}"));
    let ran = session.run(&mut fake, number, &lines).unwrap();
    assert_eq!(fake.received()[0], pressed(2));
    (stop_code(&ran), fake.received()[1..].to_vec())
}

#[test]
fn a_number_does_not_reach_the_row_that_took_the_place_of_its_own() {
    let apples = |told| row(20, "Apples", told);
    let pears = |told| row(30, "Pears", told);
    let (one, two) = (Some(100), Some(200));
    let stale = (Some(ErrorCode::StaleRef), vec![]);
    let cases = [
        // The OS says that another one is there.
        (rows([pears(two), apples(one)]), one, two),
        // It says nothing of either.
        (rows([pears(None), apples(None)]), None, None),
        // The app numbers its rows by their places.
        (
            rows([row(30, "Pears", one), row(20, "Apples", two)]),
            one,
            two,
        ),
    ];
    for (at, (now, first, second)) in cases.into_iter().enumerate() {
        let before = rows([apples(first), pears(second)]);
        assert_eq!(number_after_a_name(before, now, 11), stale, "case {at}");
    }
    // Nothing moved: the OS says that it is the same one, or cannot say,
    // and then nobody knows.
    let same = |told: [Option<u64>; 2]| rows([apples(told[0]), pears(told[1])]);
    let known = number_after_a_name(same([one, two]), same([one, two]), 11);
    assert_eq!(known, (None, vec![pressed(22)]));
    let unknown = number_after_a_name(same([None, None]), same([None, None]), 11);
    assert_eq!(unknown, stale);
}

#[test]
fn a_number_whose_element_the_os_tells_from_the_one_before_is_stale() {
    let told = |told| tree_with("Send", |send| send.identity = Some(told));
    let mut now = told(2);
    now.children[1].name = "Post".to_owned();
    let mut before = told(1);
    before.children[1].name = "Post".to_owned();
    let (code, reached) = number_after_a_name(before, now, 3);
    assert_eq!((code, reached), (Some(ErrorCode::StaleRef), vec![]));
}

/// Shows `before`, then `now` between two calls, with the look that follows
/// a batch: whether the number of before stands, and what its #11 reaches.
fn number_after_a_call(before: RawElement, now: RawElement) -> (bool, Vec<Received>) {
    let mut fake = fake_with(before);
    let mut session = timed(Mode::Background, &fake);
    let number = session.observe(&mut fake).unwrap().0;
    show(&mut fake, now);
    let same = session.settle(&mut fake).unwrap().same;
    let ran = session.run(&mut fake, number, &batch("click #11"));
    let stale = |error: Error| assert_eq!(error.code, ErrorCode::StaleRef);
    ran.map_or_else(stale, |ran| assert_eq!(ran.stopped, None));
    (same, fake.received().to_vec())
}

#[test]
fn two_alike_rows_that_swap_between_two_calls_end_the_number() {
    let alike = |first, second| rows([row(20, "Apples", first), row(30, "Apples", second)]);
    let swapped = |first, second| rows([row(30, "Apples", second), row(20, "Apples", first)]);
    let (one, two) = (Some(100), Some(200));
    assert_eq!(
        number_after_a_call(alike(one, two), swapped(one, two)),
        (false, vec![])
    );
    // They stayed where they were.
    assert_eq!(
        number_after_a_call(alike(one, two), alike(one, two)),
        (true, vec![pressed(22)])
    );
    // Nobody can tell: the OS says nothing, and the window reads as before.
    let known = number_after_a_call(alike(None, None), alike(None, None));
    assert_eq!(known, (true, vec![pressed(22)]));
    // An app that builds a button anew has not moved it: it is the only
    // one of its name.
    let anew = |told| {
        let mut root = alike(one, two);
        root.children[0].identity = Some(told);
        root
    };
    assert!(number_after_a_call(anew(1), anew(2)).0);
}

/// The message `line` stops with at once, with nothing done.
fn refused(fake: &mut FakePlatform, mode: Mode, line: &str) -> String {
    let mut session = timed(mode, fake);
    let ran = session.run(fake, 0, &batch(line)).unwrap();
    let stop = ran.stopped.expect("the line stops").error;
    assert_eq!(stop.code, ErrorCode::StaleRef, "{line}: {}", stop.message);
    assert!(fake.received().is_empty(), "{line}");
    assert_eq!(fake.slept(), millis(0), "{line}");
    stop.message
}

#[test]
fn a_disabled_twin_is_not_passed_over() {
    let twin = tree_with("Archive", |archive| archive.name = "Save draft".to_owned());
    let line = r#"click "Save draft""#;
    let said = refused(&mut fake_with(twin), Mode::Background, line);
    assert!(said.contains("the name of 2 elements"), "{said}");
    assert!(said.contains("#2 button \"Save draft\" click; #5 button \"Save draft\" disabled"));

    // A disabled field that takes no text now lists no `set`.
    let twin = tree_with("Password", |field| {
        field.name = "To".to_owned();
        field.state.enabled = false;
        (field.state.password, field.capabilities.set_value) = (false, false);
    });
    let line = r#"set "To" "sam""#;
    let said = refused(&mut fake_with(twin), Mode::Background, line);
    assert!(said.contains("#4 field \"To\"") && said.contains("; #8 field \"To\" disabled"));
}

#[test]
fn each_end_of_a_drag_is_the_only_element_of_its_name() {
    let two = rows([row(20, "Apples", None), row(30, "Pears", None)]);
    for line in [r#"drag "Save draft" "Open""#, r#"drag "Open" "Inbox""#] {
        let said = refused(&mut fake_with(two.clone()), Mode::Drive, line);
        assert!(said.contains("\"Open\" is the name of 2 elements that take `drag`"));
        assert!(said.contains("#11 button") && said.contains("#14 button"));
    }
    // An end given by number is held to the reading its caller was shown.
    let mut fake = fake_with(two);
    let mut session = timed(Mode::Drive, &fake);
    let number = session.observe(&mut fake).unwrap().0;
    let swapped = [row(30, "Pears", None), row(20, "Apples", None)];
    show(&mut fake, rows(swapped));
    let line = batch(r#"drag "Save draft" #11"#);
    let ran = session.run(&mut fake, number, &line).unwrap();
    assert_eq!(stop_code(&ran), Some(ErrorCode::StaleRef));
    assert!(fake.received().is_empty());
}

#[test]
fn a_drag_is_judged_at_both_ends_that_were_found() {
    for (named, numbered) in [
        (r#"drag "Save draft" "SEND""#, "drag #2 #3"),
        (r#"drag "Send" #6"#, "drag #3 #6"),
    ] {
        let asked = |line: &str| {
            let mut fake = fake();
            let ran = run(Mode::Drive, &mut fake, line);
            assert!(fake.received().is_empty(), "{line}");
            (fake.asked().to_vec(), stop_code(&ran))
        };
        let by_name = asked(named);
        assert_eq!(by_name.0.len(), 1, "{named}");
        assert_eq!(by_name.1, Some(ErrorCode::NeedsConfirm));
        assert_eq!(by_name, asked(numbered), "{named}");
    }
}

#[test]
fn a_yes_is_for_the_element_that_was_found_and_no_name_is_looked_up_after_it() {
    let line = r#"click "Send""#;
    // While the person was asked its button became another one, and the one
    // beside it got its name.
    let mut other = tree_with("Send", |send| send.name = "Archive all".to_owned());
    let gone = {
        let mut gone = other.clone();
        gone.children.remove(1);
        gone
    };
    other.children[0].name = "Send".to_owned();
    for next in [other, gone] {
        let (error, received) = run_as_the_screen_becomes(Mode::Background, next, line);
        assert_eq!(error.expect("it stops").code, ErrorCode::StaleRef);
        assert!(received.is_empty());
    }
    // Another of its name came: the yes was for the first, which is there.
    let twin = tree_with("Save draft", |save| save.name = "Send".to_owned());
    let (error, received) = run_as_the_screen_becomes(Mode::Background, twin, line);
    assert_eq!((error, received), (None, vec![pressed(3)]));
}

/// `tree()` whose list, #6, is called `name` and finds a row that no
/// snapshot has by its name.
fn list_of_many(name: &str) -> RawElement {
    tree_with("Inbox", |list| {
        list.name = name.to_owned();
        (list.capabilities.set_value, list.capabilities.chosen) = (true, true);
    })
}

#[test]
fn a_row_no_snapshot_has_is_judged_as_the_element_of_any_line_is() {
    // What the line stopped with, what the person was asked, and what
    // reached the platform.
    let ran = |list: &str, line: &str| {
        let mut fake = fake_with(list_of_many(list));
        let ran = run(Mode::Background, &mut fake, line);
        let asked = fake.asked().len();
        (stop_code(&ran), asked, fake.received().to_vec())
    };
    for (list, row, asks) in [
        ("Inbox", "Row 400", false),
        ("Inbox", "Delete all", true),
        ("Send to", "Row 400", true),
    ] {
        let by_name = ran(list, &format!("set \"{list}\" \"{row}\""));
        let set = Received::Action(handle(6), ElementAction::SetValue(row.to_owned()));
        let expected = if asks {
            (Some(ErrorCode::NeedsConfirm), 1, vec![])
        } else {
            (None, 0, vec![set])
        };
        assert_eq!(by_name, expected, "{list}, {row}");
        assert_eq!(by_name, ran(list, &format!("set #6 \"{row}\"")));
    }

    // Another list of the name, or a field: neither is taken.
    for role in [Role::List, Role::TextField] {
        let mut twins = list_of_many("Inbox");
        twins.children[2].name = "Inbox".to_owned();
        twins.children[2].role = role;
        let line = r#"set "Inbox" "Row 400""#;
        let said = refused(&mut fake_with(twins), Mode::Background, line);
        assert!(said.contains("the name of 2 elements"), "{said}");
    }
}
