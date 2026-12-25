//! The look that ended a batch is the first of the reads that show the window
//! at rest, where it read the window whole.

use std::time::Duration;

use super::fixtures::{batch, fake, session_with, tree, tree_with, window};
use super::{Screen, Session};
use crate::config::Limits;
use crate::modes::Mode;
use crate::platform::RawElement;
use crate::platform::fake::FakePlatform;

/// What one read of the window takes here. Every pause is far shorter.
const READ: Duration = Duration::from_secs(10);

const fn millis(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// `root`, whose elements the OS tells apart by numbers from `first` on.
fn told_apart(mut root: RawElement, first: u64) -> RawElement {
    fn number(element: &mut RawElement, next: &mut u64) {
        element.identity = Some(*next);
        *next += 1;
        for child in &mut element.children {
            number(child, next);
        }
    }
    number(&mut root, &mut { first });
    root
}

/// The window with `value` in its "To" field.
fn holding(value: &str) -> RawElement {
    let to = |to: &mut RawElement| to.value = Some(value.to_owned());
    told_apart(tree_with("To", to), 1)
}

/// A session that has observed `told_apart(tree(), 1)` on a desktop where each read takes
/// `READ`, and that can glance or not.
fn observed(glances: bool) -> (FakePlatform, Session) {
    let mut fake = fake();
    fake.set_window_after(Duration::ZERO, window(), told_apart(tree(), 1));
    if glances {
        fake.glances();
    }
    let limits = Limits {
        settle_most_millis: 60_000,
        wait_millis: 60_000,
        ..Limits::default()
    };
    let session = session_with(Mode::Background, limits).with_pause(fake.sleeper());
    let mut session = session.with_clock(fake.clock());
    session.observe(&mut fake).unwrap();
    fake.reads_in(READ);
    (fake, session)
}

/// How often the window was read whole and how long the session paused, in a
/// batch that shows `now` and the `settle` after it.
fn costs(glances: bool, now: RawElement) -> (u32, Duration) {
    let (mut fake, mut session) = observed(glances);
    let before = fake.slept();
    fake.set_window_after(before, window(), now);
    session.run(&mut fake, 1, &batch("click #2")).unwrap();
    session.settle(&mut fake).unwrap();
    let mut took = fake.slept() - before;
    let mut reads = 0;
    while took >= READ {
        (took, reads) = (took - READ, reads + 1);
    }
    (reads, took)
}

#[test]
fn the_look_that_saw_the_change_is_the_first_of_the_two_reads_at_rest() {
    assert_eq!(costs(true, holding("ana")), (2, millis(150)));
    // Without such a look there are two reads beside it, and one for each
    // element until the change.
    assert_eq!(costs(false, holding("ana")), (2, millis(150)));
}

#[test]
fn a_window_that_every_look_read_as_before_is_not_read_again() {
    // Three looks, with a pause between two.
    let as_before = told_apart(tree(), 1);
    assert_eq!(costs(true, as_before.clone()), (3, millis(300)));
    // Without such a look it is read once beside them.
    assert_eq!(costs(false, as_before), (1, millis(300)));
}

#[test]
fn a_window_that_reads_as_before_with_its_controls_built_anew_is_read_again() {
    // The handles of the old ones name nothing, and a look gives none.
    assert_eq!(costs(true, told_apart(tree(), 100)), (4, millis(300)));
    // Nor is the look enough when the OS does not tell elements apart.
    assert_eq!(costs(true, tree()), (4, millis(300)));
}

#[test]
fn a_window_that_goes_on_changing_is_read_until_two_reads_agree() {
    let (mut fake, mut session) = observed(true);
    let start = fake.slept();
    fake.set_window_after(start, window(), holding("a"));
    // It comes after the look, and before the next read ends.
    fake.set_window_after(start + READ + millis(100), window(), holding("ana"));
    let ran = session.run(&mut fake, 1, &batch("click #2")).unwrap();
    assert_eq!(ran.screen, Screen::Changed { looks: 1 });
    let settled = session.settle(&mut fake).unwrap();
    let to = settled.snapshot.element(4).unwrap().value.as_deref();
    assert_eq!((to, settled.number, settled.same), (Some("ana"), 2, false));
    let handles = settled.snapshot.handle(2).unwrap();
    assert_eq!(fake.slept() - start, READ * 3 + millis(300));
    // The refs are of the read, not of the look.
    assert!(crate::platform::Platform::element(&mut fake, handles).is_ok());
}

#[test]
fn a_look_counts_for_one_settle_and_only_while_it_is_fresh() {
    let (mut fake, mut session) = observed(true);
    session.run(&mut fake, 1, &batch("click #2")).unwrap();
    // Nobody asked for a while, and the window changed since.
    session.rest(&mut fake, millis(1000)).unwrap();
    fake.set_window_after(fake.slept(), window(), holding("late"));
    assert!(!session.settle(&mut fake).unwrap().same);

    let (mut fake, mut session) = observed(true);
    session.run(&mut fake, 1, &batch("click #2")).unwrap();
    assert!(session.settle(&mut fake).unwrap().same);
    fake.set_window_after(fake.slept(), window(), holding("late"));
    assert!(!session.settle(&mut fake).unwrap().same);
}
