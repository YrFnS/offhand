//! The look after a batch by a whole read, which sees what the batch added.

use std::time::Duration;

use super::fixtures::{batch, fake, handle, node, session_with, tree, tree_with, window};
use super::settle_long_tests;
use super::{Screen, Session};
use crate::config::Limits;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::Role;
use crate::platform::fake::FakePlatform;
use crate::platform::{Platform, RawElement};

const CHANGED: Screen = Screen::Changed { looks: 1 };
const UNCHANGED: Screen = Screen::Unchanged { looks: 3 };

/// `tree()` with one more element at its end.
fn with(role: Role, name: &str) -> RawElement {
    let mut tree = tree();
    let new = node(9, role, name, Some((100, 400, 80, 20)));
    tree.children.push(new);
    tree
}

/// A session that has observed `tree()` on a desktop that can glance.
fn observed(limits: Limits) -> (FakePlatform, Session) {
    let mut fake = fake();
    fake.glances();
    let mut session = session_with(Mode::Background, limits).with_pause(fake.sleeper());
    session.observe(&mut fake).unwrap();
    (fake, session)
}

/// What a batch sees of a window that shows `now` once it acted.
fn sees(now: RawElement) -> Screen {
    let (mut fake, mut session) = observed(Limits::default());
    fake.set_window_after(Duration::ZERO, window(), now);
    let result = session.run(&mut fake, 1, &batch("click #2")).unwrap();
    assert_eq!((result.done, result.stopped), (1, None));
    result.screen
}

#[test]
fn a_batch_that_only_adds_an_element_changed_the_screen() {
    for role in [Role::Text, Role::TextField, Role::Dialog] {
        assert_eq!(sees(with(role, "Not saved")), CHANGED, "{role:?}");
    }
    let secret = |mut tree: RawElement| {
        tree.children.last_mut().unwrap().state.password = true;
        tree
    };
    assert_eq!(sees(secret(with(Role::TextField, "PIN"))), CHANGED);
    // One that says nothing is not printed, and nobody is told of it.
    assert_eq!(sees(with(Role::Group, "")), UNCHANGED);
    assert_eq!(sees(tree()), UNCHANGED);
}

#[test]
fn a_change_of_an_element_that_was_there_is_seen_as_before() {
    let typed = tree_with("To", |to| to.value = Some("ana".to_owned()));
    assert_eq!(sees(typed), CHANGED);
    let secret = tree_with("Password", |field| field.value = Some("hunter2".to_owned()));
    assert_eq!(sees(secret), UNCHANGED, "what it holds is never looked at");
    let columns = |name: &str, unread: bool| {
        tree_with("Archive", |row| {
            row.name = name.to_owned();
            row.value = (!unread).then(|| "4 KB".to_owned());
            row.state.columns_unread = unread;
        })
    };
    assert_eq!(sees(columns("Archives", true)), CHANGED);
    assert_eq!(sees(columns("Archive", true)), UNCHANGED);
}

#[test]
fn the_handles_behind_the_refs_live_on() {
    let (mut fake, mut session) = observed(Limits::default());
    for _ in 0..2 {
        fake.set_window_after(Duration::ZERO, window(), with(Role::Text, "Saved"));
        let result = session.run(&mut fake, 1, &batch("click #2")).unwrap();
        // Each batch is compared with the snapshot, not with the last look.
        assert_eq!((result.done, result.screen), (1, CHANGED));
    }
    assert!(fake.element(handle(2)).is_ok());
}

#[test]
fn a_look_is_one_read_however_many_elements_there_are() {
    // Each read takes a second here, and an element read alone none.
    let (mut fake, mut session) = observed(Limits::default());
    fake.reads_in(Duration::from_secs(1));
    let before = fake.slept();
    session.run(&mut fake, 1, &batch("click #2")).unwrap();
    let pauses = Duration::from_millis(2 * 150);
    assert_eq!(fake.slept() - before, Duration::from_secs(3) + pauses);
}

#[test]
fn a_look_that_fails_or_finds_no_window_is_told_as_before() {
    let (mut fake, mut session) = observed(Limits::default());
    // The line asks for the stop key, the element, the stop key, the press.
    let error = Error::new(ErrorCode::Io, "the app hung");
    fake.fail_after(4, error.clone());
    let result = session.run(&mut fake, 1, &batch("click #2")).unwrap();
    assert_eq!(result.screen, Screen::Unknown { looks: 0, error });
    fake.fail_after(4, Error::new(ErrorCode::StaleRef, "gone"));
    let result = session.run(&mut fake, 1, &batch("click #2")).unwrap();
    assert_eq!(result.screen, CHANGED);
}

#[test]
fn of_a_long_window_what_came_on_screen_is_seen_and_the_rest_at_the_last_look() {
    // Five of the seven are printed, "To" the last of them on screen.
    let look = |now: RawElement| {
        let (mut quick, mut session) = settle_long_tests::observed(5);
        quick.show_at(0, now);
        let first = session.run(&mut quick, 1, &batch("click #2")).unwrap();
        let (looks, reads) = (quick.looks, quick.reads);
        // It is asked no more: it would compare with what it saw last.
        let second = session.run(&mut quick, 1, &batch("click #2")).unwrap();
        (first.screen, looks, reads, second.screen)
    };
    let added = look(with(Role::Text, "Not saved"));
    assert_eq!(added, (CHANGED, 1, 0, CHANGED));
    assert_eq!(look(tree()), (UNCHANGED, 3, 0, UNCHANGED));
    // The root is no part of what this platform looks at.
    let renamed = RawElement {
        name: "Mail (1)".to_owned(),
        ..tree()
    };
    let last = Screen::Changed { looks: 3 };
    assert_eq!(look(renamed), (last.clone(), 3, 0, last));
}
