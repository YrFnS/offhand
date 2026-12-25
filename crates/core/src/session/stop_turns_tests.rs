//! Two agents on one keyboard: what one presses of the stop key stops the
//! other never, and what the person presses stops both.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Barrier;
use std::thread;
use std::time::{Duration, Instant};

use super::fixtures::{batch, rules, tree, window};
use super::stop_key_tests::moments;
use super::{BatchResult, Session};
use crate::agents::fixtures::Folder;
use crate::config::{Actions, Limits, Safety};
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::fake::FakePlatform;
use crate::platform::{Window, WindowHandle};

const WITHIN: Duration = Duration::from_millis(200);
/// Longer than a slice of any wait, so by such a sleep the test knows the
/// key's own events.
const PACE: Duration = Duration::from_millis(60);

fn safety() -> Safety {
    Safety {
        stop_millis: 200,
        stop_settle_millis: 40,
        stop_pace_millis: 60,
        ..Safety::default()
    }
}

/// An agent in drive mode on a window of its own.
struct Agent {
    session: Session,
    desk: FakePlatform,
    number: u64,
    /// When each event of the stop key went out.
    events: Rc<RefCell<Vec<Instant>>>,
}

impl Agent {
    fn new(folder: &Folder, safety: &Safety, handle: u64) -> Self {
        let handle = WindowHandle(handle);
        let mut desk = FakePlatform::new();
        desk.set_window(Window { handle, ..window() }, tree());
        let events = Rc::<RefCell<Vec<Instant>>>::default();
        let kept = events.clone();
        let (limits, actions) = (Limits::default(), Actions::default());
        let mut session = Session::new(handle, Mode::Drive, rules(), limits, actions)
            .with_confirmation(safety)
            .with_seat(Some(folder.agent("a")))
            .with_pause(move |time| {
                if time == PACE {
                    kept.borrow_mut().push(Instant::now());
                }
                thread::sleep(time);
            });
        let number = session.observe(&mut desk).unwrap().0;
        Self {
            session,
            desk,
            number,
            events,
        }
    }

    fn run(&mut self, lines: &str) -> BatchResult {
        let lines = batch(lines);
        let ran = self.session.run(&mut self.desk, self.number, &lines);
        ran.unwrap()
    }

    /// When it pressed the stop key, which goes down and up in turn.
    fn pressed(&self) -> Vec<Instant> {
        self.events.borrow().iter().step_by(2).copied().collect()
    }
}

#[test]
fn an_agents_esc_esc_stops_no_other_agent_and_the_persons_stops_both() {
    let folder = Folder::new("stop-turns");
    let mut one = Agent::new(&folder, &safety(), 7);
    let mut other = Agent::new(&folder, &safety(), 8);
    assert_eq!(one.run("key esc*2").stopped, None);
    let pressed = one.pressed();
    assert_eq!(pressed.len(), 2);

    // The other agent's watch sees both, and cannot tell whose they are.
    other.desk.press(&pressed);
    assert_eq!(other.run("wait 1").stopped, None);
    assert!(!other.session.stopped());

    let twice = moments([10_000, 10_100]);
    for agent in [&mut one, &mut other] {
        agent.desk.press(&twice);
        assert_eq!(agent.run("wait 1").done, 0);
        assert!(agent.session.stopped());
    }
}

#[test]
fn a_press_of_the_persons_right_after_an_agents_is_hidden_from_nobody() {
    let folder = Folder::new("stop-turns-person");
    let mut one = Agent::new(&folder, &safety(), 7);
    let mut other = Agent::new(&folder, &safety(), 8);
    one.run("key esc");
    let agents = one.pressed()[0];
    // A stop too many is let be, one too few never.
    (other.desk).press(&[agents, agents + Duration::from_millis(100)]);
    assert_eq!(other.run("wait 1").done, 0);
    assert!(other.session.stopped());
}

#[test]
fn two_agents_that_press_at_once_never_make_a_stop_together() {
    let folder = Folder::new("stop-turns-both");
    let both_there = Barrier::new(2);
    let pressing = |handle| {
        let mut agent = Agent::new(&folder, &safety(), handle);
        both_there.wait();
        assert_eq!(agent.run("key esc*2").stopped, None);
        // Until the other is done too, or it would be alone.
        both_there.wait();
        agent.pressed()
    };
    let mut all = thread::scope(|scope| {
        let [one, other] = [7, 8].map(|handle| scope.spawn(move || pressing(handle)));
        [one.join().unwrap(), other.join().unwrap()].concat()
    });
    all.sort_unstable();
    assert_eq!(all.len(), 4);
    let gaps: Vec<_> = all.windows(2).map(|two| two[1] - two[0]).collect();
    assert!(gaps.iter().all(|gap| *gap > WITHIN), "{gaps:?}");
}

#[test]
fn an_agent_that_is_alone_presses_as_fast_as_ever() {
    let folder = Folder::new("stop-turns-alone");
    // So long that a slow machine does not pass for one that waits.
    let safety = Safety {
        stop_millis: 5000,
        ..safety()
    };
    let mut one = Agent::new(&folder, &safety, 7);
    one.run("key esc*2");
    let pressed = one.pressed();
    let within = Duration::from_secs(5);
    assert!(pressed[1] - pressed[0] < within, "{pressed:?}");
}

#[test]
fn where_one_press_is_a_stop_it_is_not_pressed_beside_another_agent() {
    let folder = Folder::new("stop-turns-one");
    let once = Safety {
        stop_presses: 1,
        ..safety()
    };
    let mut one = Agent::new(&folder, &once, 7);
    let other = folder.agent("b");
    let error = one.run("key esc").stopped.expect("refused").error;
    assert_eq!(error.code, ErrorCode::Refused);
    let said = "`esc` is the stop key, and one press of it stops every agent";
    assert!(error.message.starts_with(said), "{error}");
    assert!(one.desk.received().is_empty());
    drop(other);
    assert_eq!(one.run("key esc").done, 1);
}
