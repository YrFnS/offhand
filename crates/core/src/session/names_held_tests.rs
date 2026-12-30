//! A name is looked up in the reading the session holds while a look says
//! that nothing on screen moved since. Wherever that is not known, or the
//! look says nothing of the name's element, the window is read as before.

use super::fixtures::{WINDOW, batch, handle, node, show, tree, tree_with, window};
use super::settle_long_tests::{Quick, observed};
use super::{BatchResult, Session};
use crate::error::ErrorCode;
use crate::perception::Role;
use crate::platform::fake::Received;
use crate::platform::{Answer, ElementAction, ElementHandle, RawElement, Window, WindowHandle};

const SAVE: &str = r#"click "Save draft""#;

/// `tree()` with one more button "Save draft", #9, at `place` on screen or
/// with none.
fn two_saves(place: Option<(i32, i32, u32, u32)>) -> RawElement {
    let mut root = tree();
    let mut other = node(9, Role::Button, "Save draft", place);
    other.capabilities.press = true;
    root.children.push(other);
    root
}

fn run(quick: &mut Quick, session: &mut Session, lines: &str) -> BatchResult {
    session.run(quick, 1, &batch(lines)).unwrap()
}

/// The elements that were pressed, in their order.
fn pressed(quick: &Quick) -> Vec<ElementHandle> {
    let press = |received: &Received| match received {
        Received::Action(on, ElementAction::Press) => Some(*on),
        Received::Action(..) | Received::Input(_) => None,
    };
    quick.fake.received().iter().filter_map(press).collect()
}

/// Why the first line of `result` was stopped with `stale_ref`.
fn refused(result: &BatchResult) -> &str {
    let stop = result.stopped.as_ref().expect("the line is stopped");
    assert_eq!((stop.line, stop.error.code), (1, ErrorCode::StaleRef));
    &stop.error.message
}

#[test]
fn a_name_is_looked_up_in_the_snapshot_while_a_look_says_that_nothing_moved() {
    let (mut quick, mut session) = observed(5);
    let result = run(&mut quick, &mut session, SAVE);
    assert_eq!((result.done, result.stopped), (1, None));
    // One look for the name, and the three after a line that acted.
    assert_eq!((quick.reads, quick.looks), (0, 1 + 3));
    assert_eq!(pressed(&quick), [handle(2)]);
}

#[test]
fn a_name_after_a_line_that_acted_is_read_for() {
    let (mut quick, mut session) = observed(5);
    let result = run(&mut quick, &mut session, &format!("{SAVE}\n{SAVE}"));
    assert_eq!((result.done, result.stopped), (2, None));
    assert_eq!(quick.reads, 1);
    assert_eq!(pressed(&quick), [handle(2), handle(2)]);
}

#[test]
fn a_name_in_another_window_is_read_for_there() {
    let (mut quick, mut session) = observed(5);
    // A second window that lists what the first does, with its own handles.
    let other = Window {
        handle: WindowHandle(9),
        focused: false,
        ..window()
    };
    let mut theirs = tree();
    theirs.handle.0 += 9000;
    for child in &mut theirs.children {
        child.handle.0 += 9000;
    }
    quick.fake.set_window(other.clone(), theirs);
    // As an `open` line does with the window it brought.
    session.turn_to(&other, true).unwrap();
    let result = session.run(&mut quick, 1, &batch(SAVE)).unwrap();
    assert_eq!((result.done, result.stopped), (1, None));
    let there = ElementHandle(handle(2).0 + 9000);
    assert_eq!((quick.reads, pressed(&quick)), (1, vec![there]));
}

#[test]
fn a_window_that_moved_on_screen_is_read_as_it_is_now() {
    // A second button of the name came: the line is refused as before.
    let (mut quick, mut session) = observed(5);
    show(&mut quick.fake, two_saves(Some((100, 300, 80, 20))));
    let result = run(&mut quick, &mut session, SAVE);
    let why = refused(&result);
    assert!(why.contains("is the name of 2 elements that take `click`"));
    assert_eq!((quick.reads, pressed(&quick)), (1, Vec::new()));
    // The name is gone: it is waited for, and then nobody's.
    let (mut quick, mut session) = observed(5);
    let saved = |save: &mut RawElement| save.name = "Saved".to_owned();
    show(&mut quick.fake, tree_with("Save draft", saved));
    let result = run(&mut quick, &mut session, SAVE);
    let why = refused(&result);
    assert!(why.contains(r#"no element named "Save draft" takes `click`"#));
    assert!(why.starts_with("looked for 2000 ms"), "{why}");
    assert!(quick.reads > 1 && pressed(&quick).is_empty());
}

#[test]
fn a_look_that_saw_the_window_move_is_kept_in_mind_until_the_window_is_read() {
    let (mut quick, mut session) = observed(5);
    show(&mut quick.fake, two_saves(Some((100, 300, 80, 20))));
    // The next look compares with this one, and says that nothing moved.
    assert_eq!(session.moved(&mut quick), Some(true));
    let result = run(&mut quick, &mut session, SAVE);
    assert!(refused(&result).contains("is the name of 2 elements"));
    assert_eq!((quick.reads, quick.looks), (1, 1));
    assert!(pressed(&quick).is_empty());
    // That read is the one a look is held against from here on.
    show(&mut quick.fake, tree());
    let result = run(&mut quick, &mut session, SAVE);
    assert_eq!((result.done, quick.reads), (1, 2));
}

#[test]
fn where_no_look_can_tell_the_window_is_read_for_a_name() {
    // A window that is printed whole, where a change off screen counts.
    let (mut quick, mut session) = observed(500);
    let result = run(&mut quick, &mut session, SAVE);
    assert_eq!((result.done, quick.reads), (1, 1));
    // A platform that cannot look, as on Linux.
    let (mut quick, mut session) = observed(5);
    quick.able = 0;
    let result = run(&mut quick, &mut session, SAVE);
    assert_eq!((result.done, quick.reads), (1, 1));
    // A dialog the window owns now, which the snapshot was read without.
    let (mut quick, mut session) = observed(5);
    let dialog = Window {
        handle: WindowHandle(8),
        ..window()
    };
    let asks = node(1, Role::Dialog, "Sure?", Some((0, 0, 300, 200)));
    quick.fake.set_owned(WINDOW, dialog, asks);
    run(&mut quick, &mut session, SAVE);
    assert_eq!((quick.reads, quick.looks), (2, 0));
}

#[test]
fn a_name_that_fits_none_or_several_of_the_snapshot_is_read_for() {
    // Two have it in the snapshot: refused as before, by a read and no look.
    let (mut quick, mut session) = observed(5);
    show(&mut quick.fake, two_saves(Some((100, 300, 80, 20))));
    let (number, _) = session.observe(&mut quick).unwrap();
    quick.reads = 0;
    let result = session.run(&mut quick, number, &batch(SAVE)).unwrap();
    assert!(refused(&result).contains("is the name of 2 elements"));
    assert_eq!((quick.reads, quick.looks), (1, 0));
    assert!(pressed(&quick).is_empty());
    // None has it yet: it is waited for as before, and found when it comes.
    let (mut quick, mut session) = observed(5);
    let mut later = tree();
    let mut next = node(9, Role::Button, "Next", Some((100, 300, 80, 20)));
    next.capabilities.press = true;
    later.children.push(next);
    quick.show_at(300, later);
    let result = run(&mut quick, &mut session, r#"click "Next""#);
    assert_eq!((result.done, result.stopped), (1, None));
    assert!(quick.reads > 1 && pressed(&quick) == [handle(9)]);
}

#[test]
fn a_name_of_an_element_that_no_look_sees_is_read_for() {
    // Of the eight elements five are printed, and the list is none of them.
    let (mut quick, mut session) = observed(5);
    let result = run(&mut quick, &mut session, r#"scroll "Inbox" down 1"#);
    assert_eq!((result.done, quick.reads), (1, 1));
    // Seven are printed, the password field too, which a look leaves out.
    for (line, reads) in [(r#"focus "To""#, 0), (r#"focus "Password""#, 1)] {
        let (mut quick, mut session) = observed(7);
        run(&mut quick, &mut session, line);
        assert_eq!(quick.reads, reads, "{line}");
    }
}

#[test]
fn an_element_found_in_the_snapshot_is_judged_as_one_a_read_found() {
    // A risk word in its name: the person is asked, and a no presses nothing.
    for answer in [Answer::Yes, Answer::No] {
        let (mut quick, mut session) = observed(5);
        quick.fake.answer(answer);
        run(&mut quick, &mut session, r#"click "Send""#);
        assert_eq!((quick.reads, quick.fake.asked().len()), (0, 1));
        assert_eq!(pressed(&quick).len(), usize::from(answer == Answer::Yes));
    }
    // One that is disabled takes no click: the name is nobody's, by a read.
    let (mut quick, mut session) = observed(5);
    let result = run(&mut quick, &mut session, r#"click "Archive""#);
    refused(&result);
    assert!(quick.reads > 0 && pressed(&quick).is_empty());
}

#[test]
fn a_second_of_the_name_that_came_off_screen_is_not_seen() {
    // The limit this has (`docs/limits.md`): the button the caller was shown
    // is pressed. Where the window is read, two have the name, and neither.
    for (able, presses) in [(usize::MAX, vec![handle(2)]), (0, Vec::new())] {
        let (mut quick, mut session) = observed(5);
        quick.able = able;
        show(&mut quick.fake, two_saves(None));
        let result = run(&mut quick, &mut session, SAVE);
        assert_eq!(result.stopped.is_none(), able > 0);
        assert_eq!(pressed(&quick), presses);
    }
}

#[test]
fn a_second_of_the_name_that_the_call_before_brought_off_screen_is_not_seen() {
    // A call that ends with one look leaves the snapshot as it was, so the
    // next call's name is looked up in a snapshot from before that press.
    let (mut quick, mut session) = observed(5);
    run(&mut quick, &mut session, SAVE);
    let settled = session.settle_on_screen(&mut quick).unwrap();
    assert_eq!((settled.on_screen_only, settled.number), (true, 1));
    // As if that press had brought it.
    show(&mut quick.fake, two_saves(None));
    let result = run(&mut quick, &mut session, SAVE);
    assert_eq!((result.done, result.stopped, quick.reads), (1, None, 0));
    assert_eq!(pressed(&quick), [handle(2), handle(2)]);
}

#[test]
fn a_second_of_the_name_that_came_off_screen_in_a_pause_of_the_call_is_not_seen() {
    // No line read the window since the call began, as with the command
    // line, which reads it just before its lines.
    let (mut quick, mut session) = observed(5);
    quick.show_at(300, two_saves(None));
    let result = run(&mut quick, &mut session, &format!("wait 500\n{SAVE}"));
    assert_eq!((result.done, result.stopped, quick.reads), (2, None, 0));
    assert_eq!(pressed(&quick), [handle(2)]);
}
