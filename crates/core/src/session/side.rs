//! What the two sessions of one server share.
//!
//! `offhand mcp --desktop both` has a session on the person's desktop and
//! one on the agent's own, each with its own platform on its own thread.
//! To the person they are one agent, so what they must not have twice is
//! here: the stop of the stop key, whichever of them saw it; the caller's
//! own stop; the count of lines `limits.session_lines` allows; and the
//! moments in which offhand itself posted the stop key, which the watch of
//! the session that did not post it sees too. Every other session is alone
//! and shares it with nobody.
//!
//! The numbers of their snapshots are never the same: the session on the
//! person's desktop counts 1, 3, 5, the one on the agent's own 2, 4, 6. So
//! a number says which session it is of, also an old one.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::desktop::Desktop;
use crate::platform::KEPT;

/// How many stretches of own presses two sessions keep: more than the
/// presses a watch holds until they are read, since a stretch is noted
/// before its press is seen, and the watch may miss one.
const STRETCHES: usize = 2 * KEPT;

/// A stretch of moments in which offhand itself was posting the stop key.
struct Own {
    /// Just before its first event of the key.
    first: Instant,
    /// The settle time after its latest.
    last: Instant,
    /// How many times it pressed the key in them.
    pressed: usize,
    /// How many presses stamped inside them each session left out so far.
    left_out: [usize; 2],
}

#[derive(Default)]
struct Shared {
    by_key: AtomicBool,
    /// How often the caller stopped it, which never goes down.
    stops: AtomicUsize,
    /// How many of those stops were lifted. The caller's own stop holds
    /// while it is not all of them.
    lifted: AtomicUsize,
    lines: AtomicUsize,
    own: Mutex<VecDeque<Own>>,
    /// What each session has read of its watch that a later press could
    /// still complete to a stop (`stop_key::read`), oldest first.
    recent: [Mutex<Vec<Instant>>; 2],
}

/// One session's side of what it shares: with the other session of its
/// server, or, by default, with nobody.
#[derive(Clone, Default)]
pub struct Side {
    /// The desktop of one of two. None for a session that is alone.
    of_two: Option<Desktop>,
    /// How many `stops` there had been when the call was read that this
    /// session of two answers now, or answered last.
    call: Arc<AtomicUsize>,
    shared: Arc<Shared>,
}

impl Side {
    /// The two sides of one server: the person's desktop, then the agent's
    /// own.
    pub fn pair() -> [Self; 2] {
        let shared = Arc::<Shared>::default();
        [Desktop::Person, Desktop::Own].map(|desktop| Self {
            of_two: Some(desktop),
            call: Arc::default(),
            shared: shared.clone(),
        })
    }

    /// The desktop of the session that gave a snapshot this number, of two
    /// that are a `pair`. 0 is before the first on the agent's own.
    pub const fn of(number: u64) -> Desktop {
        if number % 2 == 1 {
            Desktop::Person
        } else {
            Desktop::Own
        }
    }

    /// The number after `number`, which is 0 before the first.
    pub(super) const fn next(&self, number: u64) -> u64 {
        match (self.of_two, number) {
            (None, _) | (Some(Desktop::Person), 0) => number + 1,
            (Some(Desktop::Own), 0) | (Some(_), _) => number + 2,
        }
    }

    /// The person stopped it with the stop key. Nothing takes that back.
    pub(super) fn stop_by_key(&self) {
        self.shared.by_key.store(true, SeqCst);
    }

    /// Whether the person stopped it with the stop key.
    pub fn stopped_by_key(&self) -> bool {
        self.shared.by_key.load(SeqCst)
    }

    /// The caller's own stop: no line runs after the one that runs now,
    /// until `lift`, and none of a call from before it ever.
    pub fn halt(&self) {
        self.shared.stops.fetch_add(1, SeqCst);
    }

    /// Lifts the caller's own stop, and no other. Called where `halt` is,
    /// on one thread.
    pub fn lift(&self) {
        self.shared.lifted.store(self.stops(), SeqCst);
    }

    pub fn halted(&self) -> bool {
        self.shared.lifted.load(SeqCst) != self.stops()
    }

    /// How often the caller stopped it so far, lifted or not. Of a call
    /// that is read now it tells later whether a stop came since.
    pub fn stops(&self) -> usize {
        self.shared.stops.load(SeqCst)
    }

    /// This session answers a call from here on that was read after so many
    /// `stops`. The two sessions work while more calls are read, so one of
    /// two has to be told for each call, or every stop counts as a later one.
    pub fn answers(&self, stops: usize) {
        self.call.store(stops, SeqCst);
    }

    /// Whether a stop came since the call was read that this session of two
    /// answers. One that is alone reads no call while it answers another.
    pub(super) fn overtaken(&self) -> bool {
        self.of_two.is_some() && self.call.load(SeqCst) != self.stops()
    }

    /// Counts one line more, unless `most` were counted already.
    pub(super) fn takes_line(&self, most: usize) -> bool {
        let one_more = |lines| (lines < most).then_some(lines + 1);
        let counted = self.shared.lines.try_update(SeqCst, SeqCst, one_more);
        counted.is_ok()
    }

    /// How many lines were counted.
    pub fn lines(&self) -> usize {
        self.shared.lines.load(SeqCst)
    }

    /// Goes on from `lines`, which an earlier process counted of the session
    /// that this one goes on with.
    pub fn goes_on_from(&self, lines: usize) {
        self.shared.lines.fetch_max(lines, SeqCst);
    }

    /// Whether `most` lines were counted.
    pub fn used_up(&self, most: usize) -> bool {
        self.shared.lines.load(SeqCst) >= most
    }

    /// Which of the two sessions this is. One that is alone is the first.
    fn which(&self) -> usize {
        usize::from(self.of_two == Some(Desktop::Own))
    }

    /// The presses this session has read that a later one could complete.
    pub(super) fn recent(&self) -> MutexGuard<'_, Vec<Instant>> {
        let recent = self.shared.recent[self.which()].lock();
        recent.unwrap_or_else(PoisonError::into_inner)
    }

    fn own(&self) -> MutexGuard<'_, VecDeque<Own>> {
        let own = self.shared.own.lock();
        own.unwrap_or_else(PoisonError::into_inner)
    }

    /// Offhand is about to post an event of the stop key, `down` or up: the
    /// moments from here on for `time` are its own. Noted before the post,
    /// since the other session may look at its watch right after it. An
    /// event after the end of the moments before it begins new ones, with a
    /// new count.
    pub(super) fn posts(&self, down: bool, time: Duration) {
        let (now, mut all) = (Instant::now(), self.own());
        if all.back().is_none_or(|own| now > own.last) {
            // One that is alone has looked before each event it posts, so
            // what the old moments did not use is of no use to it.
            let kept = if self.of_two.is_some() { STRETCHES } else { 1 };
            while all.len() >= kept {
                all.pop_front();
            }
            all.push_back(Own {
                first: now,
                last: now,
                pressed: 0,
                left_out: [0; 2],
            });
        }
        if let Some(own) = all.back_mut() {
            own.last = now + time;
            own.pressed = own.pressed.saturating_add(usize::from(down));
        }
    }

    /// That event was posted, or as a press `missed`, and its moments end
    /// the time `settle` from now. A press that was missed hides none.
    pub(super) fn posted(&self, missed: bool, settle: Duration) {
        if let Some(own) = self.own().back_mut() {
            own.last = Instant::now() + settle;
            own.pressed = own.pressed.saturating_sub(usize::from(missed));
        }
    }

    /// Whether this session leaves out `press` as offhand's own: one for
    /// each that was posted. Any more are the person's.
    pub(super) fn leaves_out(&self, press: Instant) -> bool {
        let side = self.which();
        let mut all = self.own();
        let own = all.iter_mut().find(|own| {
            (own.first..=own.last).contains(&press) && own.left_out[side] < own.pressed
        });
        own.map(|own| own.left_out[side] += 1).is_some()
    }
}
