//! A window with more elements than are printed comes to rest when what is
//! on screen does, on a platform that can say so without a whole read.

use std::time::{Duration, Instant};

use super::fixtures::{WINDOW, batch, fake, session_with, tree, tree_with, window};
use super::{Screen, Session};
use crate::actions::Key;
use crate::config::Limits;
use crate::error::Error;
use crate::modes::Mode;
use crate::platform::fake::FakePlatform;
use crate::platform::{
    Answer, ElementAction, ElementHandle, InputEvent, Platform, RawElement, Window, WindowHandle,
};

const fn millis(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// A platform that can look at what is on screen: every element of a tree
/// with a place there. The text "3 unread" of the fixture window has none.
pub(super) struct Quick {
    pub fake: FakePlatform,
    /// What each window showed when it was last read or looked at.
    shown: Vec<(WindowHandle, Vec<RawElement>)>,
    /// How often a window was read whole, and how often looked at.
    pub reads: usize,
    pub looks: usize,
    /// How many looks it answers before it can no longer tell.
    pub able: usize,
}

impl Quick {
    /// What `window` shows now, and whether it showed otherwise before.
    fn see(&mut self, window: WindowHandle, tree: &RawElement) -> bool {
        let on_screen = |element: &&RawElement| element.bounds.is_some();
        let now: Vec<_> = tree.children.iter().filter(on_screen).cloned().collect();
        let before = self.shown.iter().position(|(seen, _)| *seen == window);
        let before = before.map(|at| self.shown.remove(at).1);
        let moved = before.as_ref() != Some(&now);
        self.shown.push((window, now));
        moved
    }
}

impl Platform for Quick {
    crate::lacks!(capture, apps, displays, open, person_input);

    fn windows(&mut self) -> Result<Vec<Window>, Error> {
        self.fake.windows()
    }

    fn snapshot(&mut self, window: WindowHandle) -> Result<RawElement, Error> {
        self.reads += 1;
        let tree = self.fake.snapshot(window)?;
        self.see(window, &tree);
        Ok(tree)
    }

    fn moved(&mut self, window: WindowHandle) -> Result<Option<bool>, Error> {
        self.looks += 1;
        if self.looks > self.able {
            return Ok(None);
        }
        let tree = self.fake.snapshot(window)?;
        Ok(Some(self.see(window, &tree)))
    }

    fn owned(&mut self, window: WindowHandle) -> Result<Vec<WindowHandle>, Error> {
        self.fake.owned(window)
    }

    fn focused(&mut self, window: WindowHandle) -> Result<Option<RawElement>, Error> {
        self.fake.focused(window)
    }

    fn element(&mut self, element: ElementHandle) -> Result<RawElement, Error> {
        self.fake.element(element)
    }

    fn act(&mut self, element: ElementHandle, action: &ElementAction) -> Result<(), Error> {
        self.fake.act(element, action)
    }

    fn input(&mut self, event: &InputEvent) -> Result<(), Error> {
        self.fake.input(event)
    }

    fn confirm(&mut self, question: &str, wait: Duration) -> Result<Answer, Error> {
        self.fake.confirm(question, wait)
    }

    fn presses(&mut self, key: Key) -> Result<Vec<Instant>, Error> {
        self.fake.presses(key)
    }
}

/// `tree()` with `value` in the field "To", or as the text off screen.
fn holding(value: &str) -> RawElement {
    tree_with("To", |to| to.value = Some(value.to_owned()))
}

fn unread(value: &str) -> RawElement {
    tree_with("3 unread", |unread| unread.value = Some(value.to_owned()))
}

/// A session that prints `most` elements at the most and has observed
/// `tree()`, as snapshot 1. The counts start after that read.
pub(super) fn observed(most: usize) -> (Quick, Session) {
    let mut quick = Quick {
        fake: fake(),
        shown: Vec::new(),
        reads: 0,
        looks: 0,
        able: usize::MAX,
    };
    let limits = Limits {
        snapshot_elements: most,
        ..Limits::default()
    };
    let session = session_with(Mode::Background, limits).with_pause(quick.fake.sleeper());
    let mut session = session.with_clock(quick.fake.clock());
    session.observe(&mut quick).unwrap();
    quick.reads = 0;
    (quick, session)
}

impl Quick {
    pub(super) fn show_at(&mut self, at: u64, tree: RawElement) {
        self.fake.set_window_after(millis(at), window(), tree);
    }

    /// What `settle` gave in the field "To", its number, how often the
    /// window was read whole and looked at, and how long it all took.
    fn settled(&mut self, session: &mut Session) -> (Option<String>, u64, usize, usize, Duration) {
        let settled = session.settle(self).unwrap();
        let to = settled.snapshot.element(4).unwrap().value.clone();
        let number = settled.number;
        (to, number, self.reads, self.looks, self.fake.slept())
    }
}

#[test]
fn a_long_window_is_read_whole_once_more_after_it_came_to_rest() {
    let (mut quick, mut session) = observed(5);
    quick.show_at(0, holding("a"));
    quick.show_at(100, holding("an"));
    quick.show_at(250, holding("ana"));
    // Read at 0, looked at after 150, 300 and 450 ms, the last two alike,
    // then read, and looked at once more.
    let ana = (Some("ana".to_owned()), 2, 2, 4, millis(600));
    assert_eq!(quick.settled(&mut session), ana);
}

#[test]
fn a_change_that_comes_with_the_last_read_is_read_too() {
    let (mut quick, mut session) = observed(5);
    quick.show_at(0, holding("a"));
    quick.show_at(100, holding("an"));
    // The window rested from 150 to 300 ms and was read then.
    quick.show_at(350, holding("ana"));
    let ana = (Some("ana".to_owned()), 2, 3, 5, millis(750));
    assert_eq!(quick.settled(&mut session), ana);
}

#[test]
fn a_long_window_at_rest_after_its_read_is_read_no_more() {
    let (mut quick, mut session) = observed(5);
    quick.show_at(0, holding("a"));
    let a = (Some("a".to_owned()), 2, 1, 1, millis(150));
    assert_eq!(quick.settled(&mut session), a);
}

#[test]
fn what_is_off_screen_of_a_long_window_is_not_waited_for() {
    let (mut quick, mut session) = observed(5);
    quick.show_at(0, holding("a"));
    for at in (50..2000).step_by(50) {
        let mut tree = unread(&at.to_string());
        tree.children[2].value = Some("a".to_owned());
        quick.show_at(at, tree);
    }
    let a = (Some("a".to_owned()), 2, 1, 1, millis(150));
    assert_eq!(quick.settled(&mut session), a);
}

#[test]
fn a_window_that_is_printed_whole_is_read_whole_each_time() {
    // The fixture window has eight elements.
    let (mut quick, mut session) = observed(8);
    quick.show_at(0, holding("a"));
    quick.show_at(100, unread("b"));
    let settled = (None, 2, 3, 0, millis(300));
    assert_eq!(quick.settled(&mut session), settled);
}

#[test]
fn a_long_window_that_never_rests_is_read_as_it_is_after_the_most() {
    let (mut quick, mut session) = observed(5);
    for at in (0..3000).step_by(50) {
        quick.show_at(at, holding(&at.to_string()));
    }
    let last = (Some("1500".to_owned()), 2, 2, 10, millis(1500));
    assert_eq!(quick.settled(&mut session), last);
}

#[test]
fn a_platform_that_can_no_longer_tell_is_asked_for_whole_reads() {
    let (mut quick, mut session) = observed(5);
    quick.able = 1;
    quick.show_at(0, holding("a"));
    quick.show_at(100, holding("an"));
    // Read at 0, looked at after 150 and 300 ms, read after 300 and 450.
    let an = (Some("an".to_owned()), 2, 3, 3, millis(450));
    assert_eq!(quick.settled(&mut session), an);
}

#[test]
fn a_window_that_came_up_in_front_is_read_and_not_only_looked_at() {
    let (mut quick, mut session) = observed(5);
    session.run(&mut quick, 1, &batch("click #2")).unwrap();
    quick.fake.set_owned(
        WINDOW,
        Window {
            handle: WindowHandle(8),
            ..window()
        },
        tree(),
    );
    let settled = session.settle(&mut quick).unwrap();
    let read = (settled.number, settled.snapshot.elements().len());
    assert_eq!(read, (2, 16));
}

#[test]
fn after_a_batch_that_changed_nothing_one_look_says_that_the_snapshot_holds() {
    let (mut quick, mut session) = observed(5);
    let run = |quick: &mut Quick, session: &mut Session| {
        let result = session.run(quick, 1, &batch("click #2")).unwrap();
        assert_eq!((result.done, result.stopped), (1, None));
        result.screen
    };
    let unchanged = Screen::Unchanged { looks: 3 };
    assert_eq!(run(&mut quick, &mut session), unchanged);
    let settled = session.settle_on_screen(&mut quick).unwrap();
    assert!(settled.same && settled.on_screen_only);
    // The batch looked three times, and once more is enough.
    assert_eq!((settled.number, quick.reads, quick.looks), (1, 0, 3 + 1));
    // The refs of the snapshot still name what they named.
    assert_eq!(run(&mut quick, &mut session), unchanged);
    // What came up after the batch's own looks is seen by this one.
    quick.show_at(600, holding("late"));
    let settled = session.settle_on_screen(&mut quick).unwrap();
    let to = settled.snapshot.element(4).unwrap().value.as_deref();
    assert_eq!((to, settled.number), (Some("late"), 2));
    assert_eq!((quick.reads, quick.looks), (1, 4 + 3 + 2));
}

#[test]
fn a_caller_that_shows_the_window_has_it_read_after_a_batch_that_changed_nothing() {
    let (mut quick, mut session) = observed(5);
    // Off screen, where neither the batch nor a look sees it.
    quick.show_at(0, unread("9"));
    let result = session.run(&mut quick, 1, &batch("click #2")).unwrap();
    assert_eq!(result.screen, Screen::Unchanged { looks: 3 });
    let looked = session.settle_on_screen(&mut quick).unwrap();
    assert!(looked.same && looked.on_screen_only);
    let read = session.settle(&mut quick).unwrap();
    assert_eq!(
        (read.same, read.on_screen_only, read.number),
        (false, false, 2)
    );
    let unread = read.snapshot.element(7).unwrap();
    assert_eq!(unread.value.as_deref(), Some("9"));
}

#[test]
fn a_wait_for_a_text_reads_a_long_window_whole_as_rarely_as_it_can() {
    // On screen the text is found at the first look after it came.
    let (mut quick, mut session) = observed(5);
    quick.show_at(320, holding("ana"));
    let ran = session.run(&mut quick, 1, &batch(r#"wait "ana""#));
    assert_eq!(ran.unwrap().stopped, None);
    assert_eq!((quick.reads, quick.fake.slept()), (2, millis(400)));
    // Off screen no look sees it, so it is found at the next whole read.
    let (mut quick, mut session) = observed(5);
    quick.show_at(620, unread("ana"));
    let ran = session.run(&mut quick, 1, &batch(r#"wait "ana""#));
    assert_eq!(ran.unwrap().stopped, None);
    assert_eq!((quick.reads, quick.fake.slept()), (3, millis(1000)));
}

#[test]
fn a_wait_in_a_long_window_ends_with_one_whole_read_as_time_runs_out() {
    // A look takes as long as a read here.
    for took in [40, 150, 333] {
        let (mut quick, mut session) = observed(5);
        quick.fake.reads_in(millis(took));
        let started = quick.fake.slept();
        // Off screen, and too late for any read but the last one.
        let last = 2000 - took;
        quick.show_at(last - 1, unread("ana"));
        let ran = session.run(&mut quick, 1, &batch(r#"wait "ana" 2000"#));
        let ended = quick.fake.slept() - started;
        assert_eq!(ran.unwrap().stopped, None, "{took}: {ended:?}");
        assert!(ended <= millis(2000 + took), "{took}: {ended:?}");
    }
}

#[test]
fn a_batch_that_names_an_element_no_look_sees_has_the_window_read() {
    // The last one: keys go to the element an earlier batch focused.
    for (lines, typing, only_looked) in [
        ("click #2", None, true),
        ("click #2\nscroll #6 down 1", None, false),
        ("click #2", Some(6), false),
    ] {
        let (mut quick, mut session) = observed(5);
        session.typing = typing;
        let result = session.run(&mut quick, 1, &batch(lines)).unwrap();
        assert_eq!(result.screen, Screen::Unchanged { looks: 3 });
        let settled = session.settle_on_screen(&mut quick).unwrap();
        assert_eq!((settled.same, settled.on_screen_only), (true, only_looked));
    }
}
