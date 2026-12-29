//! A `drag` of drive mode: the events it posts, where the pointer rests
//! with the button down, and how the button comes up.
//!
//! A press, one move and a release that follow each other at once are no
//! drop to the system's drag and drop, which a web page's `draggable`
//! elements use too: a page heard `dragstart`, at most one `dragover`, and
//! `dragend` with no `drop` (issue 217). That drag begins on the first move
//! after the press. On each move after that it asks what is under the pointer
//! whether it takes a drop, and when the button comes up it drops on the last
//! answer it was given; a browser gives the one its page had for the move
//! before. So the pointer stops two points short of the end until the drag
//! has begun, and goes the rest in two moves: one that is asked about, and
//! one that the answer is there for.
//!
//! The rests are 0.9 s of every drag of drive mode, by the clock of the
//! tests, and of no other line. The button is down for all of them, so what
//! holds before any event of a line holds before the two short moves too,
//! which are steps on the pointer's way (`travel`), and what is at the end is
//! judged once more before the button comes up there (`lands`). A drag that
//! ends before that lets go where it began (`back`): where the pointer has
//! come, the system's drag and drop would drop.

use std::time::Duration;

use super::admit::Step;
use super::covered;
use super::held::Held;
use super::point::Place;
use super::travel::Timed;
use crate::actions::Button;
use crate::error::{Error, ErrorCode};
use crate::platform::{InputEvent, Platform, WindowHandle};
use crate::safety::RiskRules;

/// How long the pointer rests short of the end before it moves on: the time
/// an app has to begin a drag of its own on the press and the first move. A
/// browser starts the system's drag and drop only then, with a picture of
/// what is dragged, and tells its page.
// No setting: 0 is the drag that drops on nothing. A drag on the agent's own
// desktop gives a page as long before it drops (`own_drag`).
pub(super) const BEGINS: Duration = Duration::from_millis(500);

/// How long an app has to answer a move, before the next one and before the
/// button comes up: a browser asks its page whether the place takes a drop,
/// and drops only on a yes it has by then.
pub(super) const ANSWERS: Duration = Duration::from_millis(200);

/// What a drag from `start` to `end` posts, both of them pointer moves: the
/// press at the start, a move to two points short of the end, one to one
/// point short, one to the end, and the release there. The short moves come
/// from the side the start is on and go no further off than it is, and
/// where the end is the middle of an element they stay inside it: on a small
/// one they are the end itself.
pub(super) fn events(start: InputEvent, end: InputEvent, to: &Place) -> Vec<InputEvent> {
    let inside = match to {
        Place::Element(spot) => spot.element.bounds,
        Place::Point(..) => None,
    };
    let short = |by: i32| match (place(&start), place(&end)) {
        (Some(from), Some(to)) => InputEvent::PointerMove {
            x: short_of(to.0, from.0, by, inside.map(|all| (all.x, all.width))),
            y: short_of(to.1, from.1, by, inside.map(|all| (all.y, all.height))),
        },
        (None, _) | (_, None) => end.clone(),
    };
    let (two, one) = (short(2), short(1));
    vec![
        start,
        InputEvent::ButtonDown(Button::Left),
        two,
        one,
        end,
        InputEvent::ButtonUp(Button::Left),
    ]
}

/// The place `by` short of `to` on the side of `from`, no further off than
/// `from` is, and inside the `size` places from `low` on when that is given.
pub(super) fn short_of(to: i32, from: i32, by: i32, inside: Option<(i32, u32)>) -> i32 {
    let at = to - to.saturating_sub(from).clamp(-by, by);
    let Some((low, size)) = inside.filter(|(_, size)| *size > 0) else {
        return at;
    };
    let last = i64::from(low) + i64::from(size) - 1;
    let held = i64::from(at).clamp(i64::from(low), last);
    i32::try_from(held).unwrap_or(to)
}

/// Where a pointer move goes. None for any other event.
const fn place(event: &InputEvent) -> Option<(i32, i32)> {
    match event {
        InputEvent::PointerMove { x, y } => Some((*x, *y)),
        InputEvent::ButtonDown(_)
        | InputEvent::ButtonUp(_)
        | InputEvent::Wheel { .. }
        | InputEvent::KeyDown(_)
        | InputEvent::KeyUp(_)
        | InputEvent::Text(_) => None,
    }
}

/// Makes the two short moves of `events`, a drag's as `travel` laid them out,
/// steps on the pointer's way: each must lie inside the session's window where
/// no other window shows, as a step of a way that travels must. Not where an
/// end is in a window the session's owns, to which no way is travelled.
pub(super) fn laid(step: &Step<'_>, owned: bool, events: &mut [Timed]) {
    if owned || !matches!(step, Step::Drag { .. }) {
        return;
    }
    // However the way to the first stop is laid out, the release, the end
    // and the two short moves are the last four.
    let first = events.len().saturating_sub(4);
    for short in events.iter_mut().skip(first).take(2) {
        short.on_the_way = true;
    }
}

/// How long the pointer rests before an event of a drag that has `left`
/// events to post, itself among them: before each of the last two moves and
/// before the release.
pub(super) const fn rest(left: usize) -> Option<Duration> {
    match left {
        3 => Some(BEGINS),
        1 | 2 => Some(ANSWERS),
        _ => None,
    }
}

/// Before `event`, the release of the drag `step`: what is at its end by now
/// is held to `rules` once more, as it was before the press
/// (`covered::real_lands`). The app has had the rests to put something else
/// there, or the page the dragged element itself, which some move under the
/// pointer. Nobody is asked while a button is down, so what would need a yes
/// by now ends the drag, which lets go where it began (`back`): the answer
/// says that it came to lie on the end during the drag, and names both.
///
/// It asks the app, so the line looks at the stop key, the person's input
/// and the window in front after it, and posts the release right then.
pub(super) fn lands(
    platform: &mut dyn Platform,
    window: WindowHandle,
    (step, event): (&Step<'_>, &InputEvent),
    rules: &RiskRules,
) -> Result<(), Error> {
    let (Step::Drag { to, .. }, InputEvent::ButtonUp(_)) = (step, event) else {
        return Ok(());
    };
    covered::real_lands(platform, window, to, rules).map_err(|error| {
        // The line's own places were read before the press, so what is
        // refused here is what the end holds now.
        if error.code != ErrorCode::Refused {
            return error;
        }
        let said = format!(
            "the drag was ended because this came to lie on its end during the drag, and nobody \
             is asked while a button is down: {}",
            error.message
        );
        Error::new(error.code, said)
    })
}

/// A line that ended after `posted` of its events, with a button of its own
/// down that the pointer has moved since: the pointer goes back to where the
/// button went down, and the app has `ANSWERS` to answer that move before
/// `held` lets go there. That place was judged, and where the pointer had
/// come the system's drag and drop would drop. True when it went back.
///
/// The wait is what makes the move count: a release that follows a move at
/// once is dropped on the answer to the move before it, which was at the
/// place the drag was cut at. It is not watched, since the line has ended.
///
/// This move is the one event a line posts after the stop key or a pause
/// ended it, besides the releases of what it holds down. A button left to
/// come up in place can drop on something, and one move to where the drag
/// began is the lesser harm. Nothing is judged on the way back or at the
/// start again: the button has to come up somewhere, and a refusal would
/// have nowhere left to go. So it comes up on what is there by then, also
/// when the session's window is no longer in front, as on the agent's own
/// desktop (`own_drag`).
///
/// Only a drag moves between its press and its release. A pointer that is
/// not where the line left it is in the person's own hand, and is not moved:
/// the button comes up where they have it. One whose place the platform
/// cannot say is taken for theirs.
pub(super) fn back(held: &mut Held<'_>, posted: &[Timed], sleep: &mut dyn FnMut(Duration)) -> bool {
    let press = |timed: &Timed| matches!(timed.event, InputEvent::ButtonDown(_));
    let Some(pressed) = posted.iter().position(press).filter(|_| held.presses()) else {
        return false;
    };
    let last = |events: &[Timed]| events.iter().rev().find_map(|timed| place(&timed.event));
    let (Some(start), Some(at)) = (last(&posted[..pressed]), last(&posted[pressed..])) else {
        return false;
    };
    let ours = held.platform().pointer().is_ok_and(|now| now == at);
    let (x, y) = start;
    if at == start || !ours || held.post(&InputEvent::PointerMove { x, y }).is_err() {
        return false;
    }
    sleep(ANSWERS);
    true
}
