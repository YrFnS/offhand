//! Eased pointer travel in drive mode.
//!
//! With `drive.pointer_speed` above 0, a pointer move does not jump: the
//! pointer travels from where it is along a straight way that starts and
//! ends slowly (smoothstep), and each step of the way is a pointer move
//! of its own. Drive mode posts each step as it posts any event, so every
//! rule it keeps before an event holds before each step: the stop key,
//! the person's own input, the window still in front and still holding
//! each point the line names, and what the line holds down let go
//! however it ends. Each step of the way must also lie inside the
//! session's window as it is listed then, so a drag never carries the
//! button out of it, and where the platform can say which window shows
//! at a point, that window must be the one that shows at the step, as it
//! must at a point a line names (see `point`).
//!
//! The pointer travels only inside the session's window. A way that would
//! start outside it, or where the platform cannot say where the pointer
//! is, is a jump, as a move with no easing is. The later moves of a line,
//! as a drag's second, start where the line's own move before left it.
//!
//! The speed is the setting. How fine and how long a way may be is not:
//! the time of a way is cut into equal parts of `STEP` at most, or into
//! one part for each point of its longer side where that is fewer, and a
//! step is due at the end of each part. A step that would fall on the
//! point before it is not posted, so two steps can be several parts
//! apart (see `STEP`). No way takes longer than `TRAVEL_MOST`, so a line
//! posts at most `STEPS_MOST` steps for each place it moves to, however
//! slow the speed and long the way.

use std::time::Duration;

use crate::error::{Error, ErrorCode};
use crate::perception::Bounds;
use crate::platform::{InputEvent, Platform, WindowHandle};

/// The parts a way's time is cut into, with a step due at the end of
/// each: a hundredth of a second, as fine as a person can see the pointer
/// move and as an app samples it.
///
/// It is not the longest wait between two steps. A way has at most one
/// part for each point of its longer side, so on a short slow way a part
/// is longer: 14.1 ms on a diagonal at 100 points a second, the slowest
/// speed the config takes. And where a way eases, at its ends, the steps
/// of several parts round onto one point, which is posted once, and their
/// waits add up. The longest wait that makes is six such parts, 84.9 ms,
/// before the last step of a diagonal of 68 to 70 points at that speed.
/// `travel_tests` tries the ways and speeds it names and finds no longer
/// one.
pub(super) const STEP: Duration = Duration::from_millis(10);

/// The longest one way takes. A hand crosses a screen in well under a
/// second; a slow speed on a long way is cut to this, so no move holds a
/// line for long whatever the setting says.
pub(super) const TRAVEL_MOST: Duration = Duration::from_secs(1);

/// The most steps one way takes: `TRAVEL_MOST` in steps of `STEP`.
pub(super) const STEPS_MOST: u32 = 100;

/// One event of a drive line, and how long to wait before it is posted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Timed {
    pub wait: Duration,
    pub event: InputEvent,
    /// True for a step on the way to a place the line names, which must
    /// lie inside the session's window when it is posted, where no other
    /// window shows. The place itself is checked as the line's aims and
    /// points are.
    pub on_the_way: bool,
}

impl Timed {
    const fn now(event: InputEvent) -> Self {
        Self {
            wait: Duration::ZERO,
            event,
            on_the_way: false,
        }
    }
}

/// Lays out `events`, a drive line's, with each pointer move replaced by
/// the steps of its way at `speed` screen points per second. With `speed`
/// 0, and for a line with no pointer move, every event is posted at once,
/// as it always was, and the platform is asked nothing. The first move
/// travels from where the platform says the pointer is, when it is inside
/// `window` as listed now; from anywhere else it jumps.
pub(super) fn lay_out(
    platform: &mut dyn Platform,
    window: WindowHandle,
    speed: u32,
    events: Vec<InputEvent>,
) -> Vec<Timed> {
    // A line that moves no pointer, as `type` and `key`, has no way to lay
    // out, and the platform is asked nothing for it.
    let moves = |event: &InputEvent| matches!(event, InputEvent::PointerMove { .. });
    if speed == 0 || !events.iter().any(moves) {
        return events.into_iter().map(Timed::now).collect();
    }
    // A look that fails, or a window that is not listed, is no start: the
    // move jumps, and the checks before it answer for the window.
    let listed = platform.windows().ok().and_then(|listed| {
        let ours = listed.into_iter().find(|listed| listed.handle == window);
        ours.map(|ours| ours.bounds)
    });
    let pointer = platform.pointer().ok();
    let mut from = pointer.filter(|&(x, y)| listed.is_some_and(|bounds| bounds.holds(x, y)));
    let mut timed = Vec::new();
    for event in events {
        let InputEvent::PointerMove { x, y } = event else {
            timed.push(Timed::now(event));
            continue;
        };
        let Some(start) = from else {
            timed.push(Timed::now(event));
            from = Some((x, y));
            continue;
        };
        let steps = way(start, (x, y), speed);
        let last = steps.len().saturating_sub(1);
        timed.extend(
            steps
                .into_iter()
                .enumerate()
                .map(|(at, (wait, (x, y)))| Timed {
                    wait,
                    event: InputEvent::PointerMove { x, y },
                    on_the_way: at < last,
                }),
        );
        from = Some((x, y));
    }
    timed
}

/// The steps from `from` to `to` at `speed` (above 0) screen points per
/// second, each with the wait before it: the first step is past `from`,
/// the last is `to` exactly, no step is the one before it again, and the
/// waits add up to the time the way takes. A way to where the pointer is
/// already is `to` alone, at once.
pub(super) fn way(from: (i32, i32), to: (i32, i32), speed: u32) -> Vec<(Duration, (i32, i32))> {
    let dx = i64::from(to.0) - i64::from(from.0);
    let dy = i64::from(to.1) - i64::from(from.1);
    // At most one step for each point of the longer side: more would only
    // land on a point already taken.
    let reach = dx.unsigned_abs().max(dy.unsigned_abs());
    if reach == 0 {
        return vec![(Duration::ZERO, to)];
    }
    let length = (dx as f64).hypot(dy as f64);
    let time = Duration::from_secs_f64(length / f64::from(speed)).min(TRAVEL_MOST);
    let fine = time.as_nanos().div_ceil(STEP.as_nanos());
    let count = fine.clamp(1, u128::from(STEPS_MOST).min(u128::from(reach)));
    let mut steps = Vec::new();
    let (mut was, mut waited) = (from, Duration::ZERO);
    for step in 1..=count {
        let done = step as f64 / count as f64;
        let eased = done * done * (3.0 - 2.0 * done);
        let along = |start: i32, by: i64| {
            let at = i64::from(start) + (by as f64 * eased).round() as i64;
            i32::try_from(at).expect("a point between two screen points is a screen point")
        };
        let at = if step == count {
            to
        } else {
            (along(from.0, dx), along(from.1, dy))
        };
        // Rounding can land a step on the one before it, or one before
        // the last on the end: the end comes last, once.
        if at == was || (step < count && at == to) {
            continue;
        }
        let nanos = time.as_nanos() * step / count;
        let then =
            Duration::from_nanos(u64::try_from(nanos).expect("a way takes at most a second"));
        steps.push((then - waited, at));
        (was, waited) = (at, then);
    }
    steps
}

/// `refused` when a step on the way to a place the line names lies
/// outside `bounds`, the session's window as listed before the step.
pub(super) fn inside(bounds: Bounds, x: i32, y: i32) -> Result<(), Error> {
    if bounds.holds(x, y) {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::Refused,
        format!(
            "the pointer's way passes {x},{y}, outside the session's window as it is now, so the \
             rest of the line was not posted"
        ),
    ))
}

/// `refused` when the platform says another window shows at a step on
/// the way, over `window`, the session's. A platform that cannot say
/// which window shows leaves the rectangle to decide alone, as for a
/// point a line names (see `point`).
pub(super) fn shows(
    platform: &mut dyn Platform,
    window: WindowHandle,
    x: i32,
    y: i32,
) -> Result<(), Error> {
    match platform.shows_at(window, x, y) {
        Ok(true) => Ok(()),
        Ok(false) => Err(Error::new(
            ErrorCode::Refused,
            format!(
                "the pointer's way passes {x},{y}, where another window shows over the \
                 session's window, so the rest of the line was not posted"
            ),
        )),
        Err(cannot_say) if cannot_say.code == ErrorCode::Unsupported => Ok(()),
        Err(error) => Err(error),
    }
}
