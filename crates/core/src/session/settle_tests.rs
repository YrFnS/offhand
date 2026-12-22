//! The window read once it has come to rest, after a batch.

use std::time::Duration;

use super::Session;
use super::fixtures::{
    WINDOW, batch, fake, session_with, show, stop_code, tree, tree_with, window,
};
use super::own_input_tests::{observed as own, posted, text};
use super::point_fixtures::picture;
use super::stop_key_tests::{moments, quiet, watching};
use crate::config::Limits;
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::RawElement;
use crate::platform::fake::FakePlatform;

const fn millis(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// `tree()` with `value` in the field "To".
fn holding(value: &str) -> RawElement {
    tree_with("To", |to| to.value = Some(value.to_owned()))
}

/// A session that has observed `tree()`, as snapshot 1, whose sleeps move
/// the clock of `fake`.
fn observed(fake: &mut FakePlatform, limits: Limits) -> Session {
    let session = session_with(Mode::Background, limits).with_pause(fake.sleeper());
    let mut session = session.with_clock(fake.clock());
    session.observe(fake).unwrap();
    session
}

/// What the field "To" held in the window as `settle` gave it, the number
/// it came under, and whether it read as before.
fn settled(session: &mut Session, fake: &mut FakePlatform) -> (Option<String>, u64, bool) {
    let settled = session.settle(fake).unwrap();
    let to = settled.snapshot.element(4).unwrap();
    assert_eq!(settled.before.is_none(), settled.same);
    (to.value.clone(), settled.number, settled.same)
}

#[test]
fn a_window_that_changes_in_parts_is_read_whole_under_one_new_number() {
    let mut fake = fake();
    let mut session = observed(&mut fake, Limits::default());
    show(&mut fake, holding("a"));
    fake.set_window_after(millis(100), window(), holding("an"));
    fake.set_window_after(millis(250), window(), holding("ana"));
    let ana = (Some("ana".to_owned()), 2, false);
    assert_eq!(settled(&mut session, &mut fake), ana);
    // Reads at 0, 150, 300 and 450 ms: the last two are the same.
    assert_eq!(fake.slept(), millis(450));
    let run = session.run(&mut fake, 2, &batch("click #2")).unwrap();
    assert_eq!((run.done, run.stopped), (1, None));
}

#[test]
fn a_window_that_reads_as_before_keeps_its_number_and_costs_no_wait() {
    let mut fake = fake();
    let mut session = observed(&mut fake, Limits::default());
    assert_eq!(settled(&mut session, &mut fake), (None, 1, true));
    assert_eq!(fake.slept(), millis(0));
    let run = session.run(&mut fake, 1, &batch("click #2")).unwrap();
    assert_eq!((run.done, run.stopped), (1, None));
}

#[test]
fn a_window_that_never_rests_is_taken_as_it_is_after_the_most() {
    // The most is never more than one `wait` line may take.
    for (most, wait, last) in [(300, 10_000, 300), (1500, 200, 200)] {
        let mut fake = fake();
        let limits = Limits {
            settle_quiet_millis: 50,
            settle_most_millis: most,
            wait_millis: wait,
            change_looks: 1,
            ..Limits::default()
        };
        let mut session = observed(&mut fake, limits);
        for at in (0..2000).step_by(50) {
            fake.set_window_after(millis(at), window(), holding(&at.to_string()));
        }
        let (value, number, _) = settled(&mut session, &mut fake);
        assert_eq!((value, number), (Some(last.to_string()), 2));
        assert_eq!(fake.slept(), millis(last));
    }
}

#[test]
fn with_no_quiet_time_the_window_is_read_once() {
    let mut fake = fake();
    let limits = Limits {
        settle_quiet_millis: 0,
        ..Limits::default()
    };
    let mut session = observed(&mut fake, limits);
    show(&mut fake, holding("a"));
    let once = (Some("a".to_owned()), 2, false);
    assert_eq!(settled(&mut session, &mut fake), once);
    assert_eq!(fake.slept(), millis(0));
}

#[test]
fn a_read_that_fails_while_a_page_loads_is_tried_again() {
    let mut fake = fake();
    let mut session = observed(&mut fake, Limits::default());
    fake.set_window_after(millis(100), window(), holding("a"));
    // What a read asks first is the stop key.
    fake.fail_after(1, Error::new(ErrorCode::Io, "no answer"));
    let read = (Some("a".to_owned()), 2, false);
    assert_eq!(settled(&mut session, &mut fake), read);
}

#[test]
fn a_window_that_closed_is_gone_at_once_and_its_number_stands_for_nothing() {
    let mut fake = fake();
    let mut session = observed(&mut fake, Limits::default());
    fake.close(WINDOW);
    let gone = session.settle(&mut fake).map(|_| ()).unwrap_err();
    assert_eq!(gone.code, ErrorCode::StaleRef);
    assert_eq!(fake.slept(), millis(0));
    let refused = session.run(&mut fake, 1, &batch("click #2")).unwrap_err();
    assert_eq!(refused.code, ErrorCode::StaleRef);
}

#[test]
fn the_field_text_goes_to_lasts_only_while_the_window_reads_as_before() {
    let typed = |now: RawElement| {
        let mut fake = fake();
        let (mut session, number) = own(Mode::Background, Desktop::Own, &mut fake);
        let focus = session.run(&mut fake, number, &batch("focus #4")).unwrap();
        assert_eq!(focus.stopped, None);
        show(&mut fake, now);
        let number = session.settle(&mut fake).unwrap().number;
        let run = session
            .run(&mut fake, number, &batch("type \"a\""))
            .unwrap();
        (stop_code(&run), posted(&fake))
    };
    assert_eq!(typed(tree()), (None, vec![text(4, "a")]));
    // One element went, and another that reads the same stands in its place.
    let mut row_gone = tree();
    row_gone.children.pop();
    let refused = (Some(ErrorCode::Refused), Vec::new());
    assert_eq!(typed(row_gone), refused);
    assert_eq!(typed(holding("b")), refused);
}

#[test]
fn the_picture_last_sent_stays_the_one_a_point_is_a_pixel_of() {
    let mut fake = fake();
    let mut session = observed(&mut fake, Limits::default());
    session.pictured(picture(800, 600));
    show(&mut fake, holding("a"));
    assert_eq!(settled(&mut session, &mut fake).1, 2);
    assert_eq!(session.picture, Some(picture(800, 600)));
}

#[test]
fn the_persons_stop_ends_the_rest_and_a_dry_run_watches_no_key() {
    for (mode, code) in [
        (Mode::Background, Some(ErrorCode::Refused)),
        (Mode::DryRun, None),
    ] {
        let mut fake = fake();
        let (session, _) = watching(mode, &mut fake);
        let mut session = session.with_pause(fake.sleeper());
        // The first read looks at the key once, and then the rest does.
        quiet(&mut fake, 1);
        fake.press(&moments([0, 300]));
        show(&mut fake, holding("a"));
        let settled = session.settle(&mut fake).map(|settled| settled.number);
        assert_eq!(settled.map_err(|error| error.code).err(), code, "{mode:?}");
        assert_eq!(session.stopped(), code.is_some());
        // The window as it was read has no number then, and is not kept.
        assert_eq!(session.snapshot.is_none(), code.is_some());
        assert_eq!(fake.watched().is_empty(), code.is_none());
    }
}
