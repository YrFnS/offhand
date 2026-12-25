//! After a batch that acted, the session looks whether its window changed.

use std::time::Duration;

use super::fixtures::{
    batch, fake, handle, run_after_change, session_with, tree, tree_focused_on, tree_with, window,
};
use super::stop_key_tests::{moments, quiet};
use super::{Screen, Session};
use crate::config::Limits;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::Role;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{ElementAction, RawElement};

const ACTING: [Mode; 3] = [Mode::Background, Mode::Auto, Mode::Drive];
const UNCHANGED: Screen = Screen::Unchanged { looks: 3 };

const fn millis(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// `tree()` with another value in the field "To".
fn changed() -> RawElement {
    tree_with("To", |to| to.value = Some("ana".to_owned()))
}

/// A session with `limits` that has observed `tree()` on `fake`, and whose
/// sleep takes no time and moves the clock of `fake`.
fn observed(mode: Mode, fake: &mut FakePlatform, limits: Limits) -> (Session, u64) {
    let mut session = session_with(mode, limits).with_pause(fake.sleeper());
    let number = session.observe(fake).unwrap().0;
    (session, number)
}

#[test]
fn a_change_is_reported_with_the_look_that_saw_it() {
    for mode in ACTING {
        for (shows_after, seen, slept) in [
            (0, Screen::Changed { looks: 1 }, 0),
            (150, Screen::Changed { looks: 2 }, 150),
            (151, Screen::Changed { looks: 3 }, 300),
            (300, Screen::Changed { looks: 3 }, 300),
            (301, UNCHANGED, 300),
        ] {
            let mut fake = fake();
            let (mut session, number) = observed(mode, &mut fake, Limits::default());
            fake.set_window_after(millis(shows_after), window(), changed());
            let result = session.run(&mut fake, number, &batch("click #2")).unwrap();

            let case = format!("{mode:?}, a change after {shows_after} ms");
            assert_eq!(result.screen, seen, "{case}");
            // No change seen is no failure: the line ran.
            assert_eq!((result.done, result.stopped, result.dropped), (1, None, 0));
            assert_eq!(fake.slept(), millis(slept), "{case}");
        }
    }
}

#[test]
fn a_look_replaces_no_snapshot_and_acts_on_nothing() {
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Background, &mut fake, Limits::default());
    fake.set_window_after(millis(150), window(), changed());
    let click = batch("click #2");
    let first = session.run(&mut fake, number, &click).unwrap();
    assert_eq!(first.screen, Screen::Changed { looks: 2 });

    // The same snapshot is current, and its refs are as good as before.
    let second = session.run(&mut fake, number, &click).unwrap();
    assert_eq!((second.done, second.stopped), (1, None));
    // It is still compared with that snapshot, not with the first look.
    assert_eq!(second.screen, Screen::Changed { looks: 1 });
    let press = Received::Action(handle(2), ElementAction::Press);
    assert_eq!(fake.received(), [press.clone(), press]);
    assert_eq!(session.observe(&mut fake).unwrap().0, number + 1);
}

#[test]
fn the_looks_and_the_pause_come_from_the_limits() {
    for (looks, pause, seen, slept) in [
        (5, 40, Screen::Unchanged { looks: 5 }, 160),
        (1, 150, Screen::Unchanged { looks: 1 }, 0),
        (2, 0, Screen::Unchanged { looks: 2 }, 0),
        (0, 150, Screen::NotLooked, 0),
    ] {
        let limits = Limits {
            change_looks: looks,
            change_pause_millis: pause,
            ..Limits::default()
        };
        let mut fake = fake();
        let (mut session, number) = observed(Mode::Background, &mut fake, limits);
        let result = session.run(&mut fake, number, &batch("click #2")).unwrap();
        assert_eq!(result.screen, seen, "{looks} looks, {pause} ms");
        assert_eq!(fake.slept(), millis(slept), "{looks} looks, {pause} ms");
    }
}

#[test]
fn a_look_compares_each_element_with_what_the_snapshot_listed() {
    let differs = |now: RawElement| {
        let (result, _) = run_after_change(Mode::Background, now, "click #2");
        assert_eq!(result.done, 1);
        let seen = result.screen;
        assert!(seen == Screen::Changed { looks: 1 } || seen == UNCHANGED);
        seen != UNCHANGED
    };
    assert!(!differs(tree()));
    assert!(differs(changed()), "a value");
    assert!(differs(
        tree_with("3 unread", |text| text.name = "4 unread".to_owned())
    ));
    assert!(differs(tree_with("3 unread", |text| text.role = Role::Link)));
    assert!(differs(tree_with("Archive", |it| it.state.enabled = true)));
    assert!(differs(tree_focused_on("Password")), "the focus moved");
    let scrolled = |list: &mut RawElement| list.bounds.iter_mut().for_each(|at| at.y -= 40);
    assert!(differs(tree_with("Inbox", scrolled)), "a place on screen");
    let mut gone = tree();
    gone.children.pop();
    assert!(differs(gone), "an element is gone");

    // What a password field holds is never looked at.
    let typed = |field: &mut RawElement| field.value = Some("hunter2".to_owned());
    assert!(!differs(tree_with("Password", typed)));
}

/// The window read alone, without what is below it, says nothing of a page.
#[test]
fn a_window_whose_page_did_not_come_did_not_change_when_it_is_read_alone() {
    let missing = || {
        let mut tree = tree();
        tree.state.page_unread = true;
        tree.state.page_withheld = true;
        tree.state.elements_unread = true;
        tree
    };
    let mut fake = fake();
    fake.set_window(window(), missing());
    let (mut session, number) = observed(Mode::Background, &mut fake, Limits::default());
    fake.set_window_after(millis(0), window(), tree());
    let result = session.run(&mut fake, number, &batch("click #2")).unwrap();
    assert_eq!(result.screen, UNCHANGED);
}

/// A snapshot has a time for the columns of all rows, and a row read alone
/// has its own: that it has them now is no change.
#[test]
fn a_row_whose_columns_were_not_read_did_not_change_when_they_are() {
    for (name, seen) in [
        ("Archive", UNCHANGED),
        ("Archives", Screen::Changed { looks: 1 }),
    ] {
        let mut fake = fake();
        let unread = tree_with("Archive", |row| row.state.columns_unread = true);
        fake.set_window(window(), unread);
        let (mut session, number) = observed(Mode::Background, &mut fake, Limits::default());
        let read = tree_with("Archive", |row| {
            (row.name, row.value) = (name.to_owned(), Some("4 KB".to_owned()));
        });
        fake.set_window_after(millis(0), window(), read);
        let result = session.run(&mut fake, number, &batch("click #2")).unwrap();
        assert_eq!(result.screen, seen, "{name}");
    }
}

#[test]
fn a_look_reads_no_more_elements_than_a_snapshot_prints() {
    let limits = Limits {
        snapshot_elements: 3,
        ..Limits::default()
    };
    // "To" is #4, and "Send" is #3.
    for (now, seen) in [
        (changed(), UNCHANGED),
        (
            tree_with("Send", |send| send.state.enabled = false),
            Screen::Changed { looks: 1 },
        ),
    ] {
        let mut fake = fake();
        let (mut session, number) = observed(Mode::Background, &mut fake, limits.clone());
        fake.set_window_after(millis(0), window(), now);
        let result = session.run(&mut fake, number, &batch("click #2")).unwrap();
        assert_eq!(result.screen, seen);
    }
}

#[test]
fn a_look_reads_what_is_on_screen_past_the_cap() {
    let limits = Limits {
        snapshot_elements: 3,
        ..Limits::default()
    };
    // "Save draft" and "Send" are moved out of the window, so "To", #4, is
    // among the three on screen that a snapshot prints.
    let away = |mut root: RawElement| {
        for button in &mut root.children[..2] {
            button.bounds.iter_mut().for_each(|at| at.y += 5000);
        }
        root
    };
    let mut fake = fake();
    fake.set_window_after(millis(0), window(), away(tree()));
    let (mut session, number) = observed(Mode::Background, &mut fake, limits);
    fake.set_window_after(millis(0), window(), away(changed()));
    let result = session.run(&mut fake, number, &batch("click #2")).unwrap();
    assert_eq!(result.screen, Screen::Changed { looks: 1 });
}

#[test]
fn a_read_that_fails_midway_leaves_the_batch_its_own_result() {
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Background, &mut fake, Limits::default());
    // The line asks the platform four things: the stop key, the element,
    // the stop key, the press. The first look reads eight elements, the
    // pause looks at the stop key three times, and the second look fails
    // at its fourth element.
    let error = Error::new(ErrorCode::Io, "the app hung");
    fake.fail_after(4 + 8 + 3 + 3, error.clone());
    let result = session.run(&mut fake, number, &batch("click #2")).unwrap();

    assert_eq!((result.done, result.stopped, result.dropped), (1, None, 0));
    assert_eq!(result.screen, Screen::Unknown { looks: 1, error });
    assert_eq!(fake.slept(), millis(150), "no look follows the failed one");
    assert_eq!(fake.received().len(), 1);
    // The snapshot is as current as it was.
    let again = session.run(&mut fake, number, &batch("click #2")).unwrap();
    assert_eq!((again.done, again.screen), (1, UNCHANGED));
}

#[test]
fn the_stop_key_ends_the_waiting_and_the_session() {
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Background, &mut fake, Limits::default());
    // The line's two looks at the stop key, then the first look of the
    // pause after the first look at the window.
    quiet(&mut fake, 2);
    fake.press(&moments([0, 300]));
    let result = session.run(&mut fake, number, &batch("click #2")).unwrap();

    assert_eq!((result.done, result.stopped, result.dropped), (1, None, 0));
    let Screen::Unknown { looks: 1, error } = result.screen else {
        panic!("the waiting ended otherwise: {:?}", result.screen);
    };
    assert_eq!(error.code, ErrorCode::Refused);
    assert!(error.message.contains("stopped the session"), "{error:?}");
    assert_eq!(fake.slept(), millis(50), "one slice of the pause");
    assert!(session.stopped());
    let again = session.run(&mut fake, number, &batch("click #2"));
    assert_eq!(again.unwrap_err().code, ErrorCode::Refused);
    assert_eq!(fake.received().len(), 1);
}

#[test]
fn the_stop_key_is_looked_at_before_each_later_look_when_the_pause_is_zero() {
    let limits = Limits {
        change_looks: 4,
        change_pause_millis: 0,
        ..Limits::default()
    };
    // The person stops the session during look number `during`. Until
    // then the stop key is looked at `unseen` times: twice by the line,
    // then once before each look at the window after the first.
    for (during, unseen) in (1..=4_u32).zip(2..) {
        let mut fake = fake();
        let (mut session, number) = observed(Mode::Background, &mut fake, limits.clone());
        quiet(&mut fake, unseen);
        fake.press(&moments([0, 300]));
        let result = session.run(&mut fake, number, &batch("click #2")).unwrap();

        assert_eq!((result.done, result.stopped, result.dropped), (1, None, 0));
        assert_eq!(fake.slept(), millis(0), "no pause is slept");
        // No look follows the last, so nothing looks at the stop key then.
        if during == 4 {
            assert_eq!(result.screen, Screen::Unchanged { looks: 4 });
            assert!(!session.stopped());
            continue;
        }
        let Screen::Unknown { looks, error } = result.screen else {
            panic!("look {during}: the looking went on: {:?}", result.screen);
        };
        assert_eq!((looks, error.code), (during, ErrorCode::Refused));
        assert!(error.message.contains("stopped the session"), "{error:?}");
        assert!(session.stopped());
    }
}

#[test]
fn a_batch_that_did_not_act_does_not_look() {
    // The screen has changed since the snapshot, so a look would say so.
    let looked = |mode: Mode, lines: &str| {
        let mut fake = fake();
        let (mut session, number) = observed(mode, &mut fake, Limits::default());
        fake.set_window_after(millis(0), window(), changed());
        session
            .run(&mut fake, number, &batch(lines))
            .unwrap()
            .screen
    };
    assert_eq!(looked(Mode::DryRun, "click #2"), Screen::NotLooked);
    assert_eq!(looked(Mode::Background, "wait 20"), Screen::NotLooked);
    // The first line is refused, so none acted.
    assert_eq!(
        looked(Mode::Background, "click #99\nclick #2"),
        Screen::NotLooked
    );
    // One acted before the line that stopped the batch.
    let seen = Screen::Changed { looks: 1 };
    assert_eq!(looked(Mode::Background, "click #2\nclick #99"), seen);
    assert_eq!(looked(Mode::Background, "wait 20\nfocus #4"), seen);
}

#[test]
fn a_batch_looks_at_nothing_without_a_snapshot_or_after_a_stop() {
    // No `observe` came first, so there is nothing to compare with.
    let mut fake = fake();
    let mut session = session_with(Mode::Drive, Limits::default()).with_pause(fake.sleeper());
    let result = session.run(&mut fake, 0, &batch("key tab")).unwrap();
    assert_eq!((result.done, result.screen), (1, Screen::NotLooked));

    // The person stops the session before the second line.
    let mut fake = self::fake();
    let (mut session, number) = observed(Mode::Background, &mut fake, Limits::default());
    quiet(&mut fake, 2);
    fake.press(&moments([0, 300]));
    let lines = batch("click #2\nclick #2");
    let result = session.run(&mut fake, number, &lines).unwrap();
    assert_eq!((result.done, result.dropped), (1, 0));
    assert_eq!(result.screen, Screen::NotLooked);
    assert_eq!(fake.slept(), millis(0));
}
