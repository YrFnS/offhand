//! `wait` and a line that names its element, in a window with a list whose
//! app made no element for some of its rows, or a text read in part.

use super::fixtures::{batch, fake_with, node, tree, tree_with, window};
use super::names_tests::{millis, timed};
use super::{BatchResult, Screen};
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::perception::Role;
use crate::platform::RawElement;
use crate::platform::fake::FakePlatform;

/// The fixture window with the rows of `loaded` in its list "Inbox", which
/// has more, scrolled down to `scrolled` percent.
fn inbox(loaded: impl IntoIterator<Item = u64>, scrolled: u8) -> RawElement {
    tree_with("Inbox", |list| {
        list.children = loaded.into_iter().map(row).collect();
        list.state.rows_unread = true;
        list.state.scrolled = Some(scrolled);
        (list.capabilities.set_value, list.capabilities.chosen) = (true, true);
    })
}

/// A row that says no more than that it is one: what is in it tells it from
/// the others, as in a table.
fn row(number: u64) -> RawElement {
    let mut row = node(100 + number, Role::ListItem, "order", None);
    let cell = format!("Row {number}.");
    row.children = vec![node(1000 + number, Role::Text, &cell, None)];
    row.identity = Some(number);
    row
}

/// Runs `line` on a window that its caller was shown as `before` and that
/// shows `now` after `after` milliseconds.
fn run(
    before: RawElement,
    (after, now): (u64, RawElement),
    line: &str,
) -> (BatchResult, FakePlatform) {
    let mut fake = fake_with(before);
    let mut session = timed(Mode::Background, &fake);
    let number = session.observe(&mut fake).unwrap().0;
    fake.set_window_after(millis(after), window(), now);
    let ran = session.run(&mut fake, number, &batch(line)).unwrap();
    (ran, fake)
}

/// Runs `line` in a window that shows `before` and, 300 ms later, `now`:
/// what stopped it, and the milliseconds it took.
fn wait(before: RawElement, now: RawElement, line: &str) -> (Option<String>, u128) {
    let (ran, fake) = run(before, (300, now), line);
    let stopped = ran.stopped.map(|stop| {
        assert_eq!(stop.error.code, ErrorCode::StaleRef);
        stop.error.message
    });
    (stopped, fake.slept().as_millis())
}

const GONE: &str = r#"wait "Row 5." gone 1000"#;
const ROWS: &str = "rows not searched, as the app has not loaded them, in #6 list \"Inbox\": \
                    `scroll` #6 and search again, or choose one by its exact name, as `set #6 \
                    \"name\"`";

#[test]
fn a_row_that_scrolled_away_is_not_gone() {
    for now in [
        inbox(20..30, 40),
        inbox(6..16, 12),
        inbox(1..5, 0),
        // The one before it kept its element, as that with the focus does.
        inbox([4, 20, 21], 40),
    ] {
        let (stopped, _) = wait(inbox(1..9, 0), now, GONE);
        let said = "the text \"Row 5.\" was last seen where not all is read, after 1000 ms; ";
        assert_eq!(stopped, Some(format!("{said}{ROWS}")));
    }
}

#[test]
fn a_row_is_gone_when_its_neighbours_stand_side_by_side() {
    // One that was taken out of the middle, also after the list scrolled.
    for (now, scrolled) in [(1..9, 0), (3..12, 10)] {
        let now = inbox(now.filter(|row| *row != 5), scrolled);
        assert_eq!(wait(inbox(1..9, 0), now, GONE), (None, 300));
    }
    // The first of the list, and the last.
    assert_eq!(wait(inbox(5..9, 0), inbox(6..10, 0), GONE), (None, 300));
    assert_eq!(wait(inbox(1..6, 100), inbox(1..5, 100), GONE), (None, 300));
    // A list that is read whole now has it nowhere.
    let mut whole = inbox(1..5, 0);
    whole.children[4].state.rows_unread = false;
    assert_eq!(wait(inbox(1..9, 0), whole, GONE), (None, 300));
    // And one that is no longer there.
    assert_eq!(wait(inbox(1..9, 0), tree(), GONE), (None, 300));
}

/// Most windows with a long list are waited for on account of something
/// else, which the list must not hold up.
#[test]
fn a_text_that_was_not_in_the_list_is_gone_when_it_is_not_seen() {
    let mut before = inbox(1..9, 0);
    before.children.push(node(50, Role::Text, "Loading", None));
    let line = r#"wait "loading" gone 1000"#;
    assert_eq!(wait(before, inbox(1..9, 0), line), (None, 300));
    // Nor one that went before anybody saw it.
    let (list, same) = (inbox(1..9, 0), inbox(1..9, 0));
    assert_eq!(wait(list, same, line), (None, 0));
}

#[test]
fn a_text_that_was_in_a_long_one_is_not_gone_while_that_is_read_in_part() {
    let log = |value: &str, unread| {
        tree_with("To", |field| {
            field.value = Some(value.to_owned());
            field.state.text_unread = unread;
        })
    };
    let (stopped, _) = wait(log("Row 5. then", true), log("New. Row", true), GONE);
    let said = "the text \"Row 5.\" was last seen where not all is read, after 1000 ms; text not \
                searched, as no more than its start was read, in #4 field \"To\": read it by \
                within and from 0";
    assert_eq!(stopped.as_deref(), Some(said));
    let whole = wait(log("Row 5. then", true), log("New.", false), GONE);
    assert_eq!(whole, (None, 300));
}

#[test]
fn a_text_and_a_name_that_are_not_found_say_where_they_may_be() {
    let list = || inbox(1..9, 0);
    let (stopped, _) = wait(list(), list(), r#"wait "Row 400." 1000"#);
    let said = format!("the text \"Row 400.\" was not seen after 1000 ms; {ROWS}");
    assert_eq!(stopped, Some(said));
    let (stopped, _) = wait(list(), list(), r#"select "Row 400.""#);
    let said = format!("looked for 2000 ms: no element named \"Row 400.\" takes `select` ({ROWS})");
    assert_eq!(stopped, Some(said));
    // In a window that is read whole they say what they said.
    let (stopped, _) = wait(tree(), tree(), r#"wait "Row 400." 1000"#);
    let said = "the text \"Row 400.\" was not seen after 1000 ms";
    assert_eq!(stopped.as_deref(), Some(said));
}

/// A list read alone, as the look after a batch reads each element, says
/// nothing of its rows, and a text nothing of what was below it.
#[test]
fn what_was_not_read_is_no_change_when_it_is_read_alone() {
    let marked = |unread| {
        tree_with("Inbox", |list| {
            (list.state.rows_unread, list.state.text_unread) = (unread, unread);
        })
    };
    let (ran, _) = run(marked(true), (0, marked(false)), "click #2");
    assert_eq!(ran.screen, Screen::Unchanged { looks: 3 });
}
