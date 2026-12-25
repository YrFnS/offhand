//! A session nobody calls for long: whatever number of presses of its stop
//! key goes unread, it is stopped by exactly the presses that would have
//! stopped it with every one of them kept.

use std::sync::Arc;
use std::time::{Duration, Instant};

use super::fixtures::{batch, fake, session};
use super::side::Side;
use super::stop_key::{is_stop, read};
use crate::actions::Key;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::fake::FakePlatform;
use crate::platform::{
    Answer, ElementAction, ElementHandle, InputEvent, KEPT, Platform, RawElement, ReadPresses,
    Unread, Window, WindowHandle,
};

/// A stop: how many presses, within how long.
type Rule = (usize, Duration);

const SECOND: Duration = Duration::from_secs(1);

fn reader(side: &Side, rule: Rule) -> ReadPresses {
    let side = side.clone();
    Arc::new(move |pressed| read(&side, rule, pressed))
}

/// The buffer of a watch whose session is `side`, read by `rule`.
fn watch(side: &Side, rule: Rule) -> Unread {
    let mut unread = Unread::default();
    unread.read_by(&reader(side, rule));
    unread
}

/// The session looks, as before each of its lines.
fn look(unread: &mut Unread, side: &Side, rule: Rule) {
    let pressed = unread.take().expect("the watch never breaks");
    assert!(pressed.len() <= KEPT);
    read(side, rule, pressed);
    assert!(
        side.recent().len() < rule.0,
        "it keeps no more than it needs"
    );
}

/// The same numbers in every run (xorshift).
struct Dice(u64);

impl Dice {
    /// One of `0..sides`.
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % sides
    }
}

/// Presses that are each later than a stop allows, but for a few groups of
/// the rule's own count that are just close enough, or just not.
fn mostly_apart(dice: &mut Dice, (count, within): Rule, long: usize) -> Vec<Instant> {
    let nano = Duration::from_nanos(1);
    let mut now = Instant::now();
    let mut presses = Vec::new();
    while presses.len() < long {
        now += within + nano + Duration::from_millis(dice.roll(5));
        presses.push(now);
        if dice.roll(long as u64) == 0 {
            // From the first of the group to its last, exactly the limit or
            // one past it.
            let over = nano * u32::from(dice.roll(3) > 0);
            for _ in 2..count {
                presses.push(now);
            }
            now += within + over;
            presses.push(now);
        }
    }
    presses
}

/// Presses at any distance from one another.
fn anyhow(dice: &mut Dice, long: usize) -> Vec<Instant> {
    let mut now = Instant::now();
    let widest = [1, 3, 200, 2000][dice.roll(4) as usize];
    let press = |_| {
        now += Duration::from_millis(dice.roll(widest));
        now
    };
    (0..long).map(press).collect()
}

#[test]
fn it_stops_exactly_when_an_unbounded_list_holds_a_stop() {
    let mut dice = Dice(0x5eed);
    let (mut stops, mut goes_on) = (0, 0);
    for round in 0..600 {
        let count = 1 + dice.roll(6) as usize;
        let within = [0, 1, 200, 600, u64::from(u32::MAX)][dice.roll(5) as usize];
        let rule = (count, Duration::from_millis(within));
        let long = [1, KEPT - 1, KEPT, KEPT + 1, 2 * KEPT + 1, 2000][dice.roll(6) as usize];
        let presses = if round % 3 == 0 {
            anyhow(&mut dice, long)
        } else {
            mostly_apart(&mut dice, rule, long)
        };
        // How often the session looks meanwhile: never, or at times.
        let looks = [u64::MAX, 400, 20][dice.roll(3) as usize];

        let side = Side::default();
        let mut unread = watch(&side, rule);
        for (at, press) in presses.iter().enumerate() {
            assert!(unread.keep(*press), "it never breaks");
            if dice.roll(looks) == 0 {
                look(&mut unread, &side, rule);
                let held = is_stop(&presses[..=at], count, rule.1);
                assert_eq!(side.stopped_by_key(), held, "round {round}, press {at}");
            }
        }
        look(&mut unread, &side, rule);
        let held = is_stop(&presses, count, rule.1);
        assert_eq!(side.stopped_by_key(), held, "round {round}: {rule:?}");
        if held {
            stops += 1;
        } else {
            goes_on += 1;
        }
    }
    assert!(stops > 100 && goes_on > 100, "{stops} and {goes_on}");
}

#[test]
fn one_stop_among_the_old_presses_is_seen_wherever_it_lies() {
    let rule = (2, SECOND);
    let start = Instant::now();
    let long = 3 * KEPT;
    for at in 1..long {
        for (gap, stops) in [(SECOND, true), (SECOND * 2, false)] {
            let side = Side::default();
            let mut unread = watch(&side, rule);
            let mut now = start;
            for press in 0..long {
                now += if press == at { gap } else { SECOND * 2 };
                unread.keep(now);
            }
            look(&mut unread, &side, rule);
            assert_eq!(side.stopped_by_key(), stops, "at {at}");
        }
    }
}

/// Offhand presses the key on the one desktop, while the session on the
/// other is called by nobody. Each time it presses as often, at one moment,
/// as would be a stop of the person's.
#[test]
fn presses_offhand_posted_are_told_from_the_persons_however_many_there_are() {
    let turns = 2 * KEPT + 100;
    // The turn at which the person presses, enough for a stop or one less.
    for theirs in [0, 1, KEPT / 2, KEPT, turns - 1] {
        for (enough, stops) in [(1, false), (1, true), (2, false), (2, true)] {
            let rule = (enough, Duration::ZERO);
            let pressed = if stops { enough } else { enough - 1 };
            let [posts, idle] = Side::pair();
            let mut unread = watch(&idle, rule);
            for turn in 0..turns {
                // Longer than this test takes: `posted` ends it below.
                (0..enough).for_each(|_| posts.posts(true, SECOND * 3600));
                let own = Instant::now();
                (0..enough).for_each(|_| assert!(unread.keep(own)));
                posts.posted(false, Duration::ZERO);
                let ended = Instant::now();
                while Instant::now() <= ended {}
                if turn == theirs {
                    let press = Instant::now();
                    (0..pressed).for_each(|_| assert!(unread.keep(press)));
                    while Instant::now() <= press {}
                }
            }
            look(&mut unread, &idle, rule);
            let what = format!("{pressed} of {enough} at {theirs}");
            assert_eq!(idle.stopped_by_key(), stops, "{what}");
            assert_eq!(posts.stopped_by_key(), stops, "a stop is for both");
        }
    }
}

/// A desktop whose watch holds what `Unread` holds.
struct Watched {
    fake: FakePlatform,
    unread: Option<Unread>,
}

impl Watched {
    fn new() -> Self {
        let (fake, unread) = (fake(), None);
        Self { fake, unread }
    }

    fn press(&mut self, presses: &[Instant]) {
        let unread = self.unread.as_mut().expect("a watch runs");
        assert!(presses.iter().all(|press| unread.keep(*press)));
    }
}

impl Platform for Watched {
    crate::lacks!(capture, apps, displays, open, person_input);

    fn windows(&mut self) -> Result<Vec<Window>, Error> {
        self.fake.windows()
    }

    fn snapshot(&mut self, window: WindowHandle) -> Result<RawElement, Error> {
        self.fake.snapshot(window)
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

    fn presses(&mut self, _: Key) -> Result<Vec<Instant>, Error> {
        self.unread.get_or_insert_default().take()
    }

    fn read_presses_by(&mut self, reader: &ReadPresses) {
        self.unread.get_or_insert_default().read_by(reader);
    }
}

/// `count` presses, one a second from `from` on.
fn lone(from: Instant, count: u32) -> Vec<Instant> {
    (0..count).map(|second| from + SECOND * second).collect()
}

#[test]
fn an_idle_session_goes_on_after_any_number_of_lone_presses() {
    let mut desk = Watched::new();
    let mut session = session(Mode::Background);
    let (number, _) = session.observe(&mut desk).unwrap();
    for idle in 0..3 {
        desk.press(&lone(Instant::now() + SECOND * 10_000 * idle, 5000));
        let result = session.run(&mut desk, number, &batch("click #2")).unwrap();
        assert_eq!((result.done, result.stopped), (1, None));
    }
}

#[test]
fn a_stop_long_ago_in_an_idle_session_still_stops_it() {
    let mut desk = Watched::new();
    let mut session = session(Mode::Background);
    let (number, _) = session.observe(&mut desk).unwrap();
    let start = Instant::now();
    desk.press(&lone(start, 700));
    let soon = start + SECOND * 700;
    desk.press(&[soon, soon + SECOND / 2]);
    desk.press(&lone(soon + SECOND * 2, 3000));
    let refused = session.run(&mut desk, number, &batch("click #2"));
    assert_eq!(refused.unwrap_err().code, ErrorCode::Refused);
    assert!(session.stopped() && desk.fake.received().is_empty());
}

/// A server makes a new session for another window, and its watch goes on.
/// The person may press the key once before that and once after.
#[test]
fn a_stop_that_begins_before_a_session_follows_another_stops_the_new_one() {
    for (gap, stops) in [(SECOND / 2, true), (SECOND * 2, false)] {
        // The first of the two is what the watch had just handed over, or
        // what it holds, when the new session looks.
        for before in [KEPT as u32 - 1, KEPT as u32, KEPT as u32 + 1] {
            let side = Side::default();
            let mut desk = Watched::new();
            let mut first = session(Mode::Background).with_side(side.clone());
            first.observe(&mut desk).unwrap();
            let start = Instant::now();
            desk.press(&lone(start, before));
            // One look more of the first, or none.
            if before == KEPT as u32 {
                first.may_act(&mut desk).unwrap();
            }
            drop(first);
            desk.press(&[start + SECOND * (before - 1) + gap]);
            let mut next = session(Mode::Background).with_side(side.clone());
            assert_eq!(next.may_act(&mut desk).is_err(), stops, "{before}");
        }
    }
}
