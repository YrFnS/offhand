//! A `drag` of drive mode: the events it posts, and where the pointer rests
//! with the button down.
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
//! tests, and of no other line.

use std::time::Duration;

use crate::actions::Button;
use crate::platform::InputEvent;

/// How long the pointer rests short of the end before it moves on: the time
/// an app has to begin a drag of its own on the press and the first move. A
/// browser starts the system's drag and drop only then, with a picture of
/// what is dragged, and tells its page.
// No setting: 0 is the drag that drops on nothing. A drag on the agent's own
// desktop gives a page as long before it drops (`own_drag`).
pub(super) const BEGINS: Duration = Duration::from_millis(500);

/// How long an app has to answer each of the last two moves, before the
/// next one and before the release: a browser asks its page whether the
/// place takes a drop, and drops only on a yes it has by then.
pub(super) const ANSWERS: Duration = Duration::from_millis(200);

/// What a drag from `start` to `end` posts, both of them pointer moves: the
/// press at the start, a move to two points short of the end, one to one
/// point short, one to the end, and the release there.
pub(super) fn events(start: InputEvent, end: InputEvent) -> Vec<InputEvent> {
    let short = |by: i32| match (place(&start), place(&end)) {
        (Some(from), Some(to)) => {
            // On the side the start is on, and no further off than it is.
            let back = |to: i32, from: i32| to - to.saturating_sub(from).clamp(-by, by);
            InputEvent::PointerMove {
                x: back(to.0, from.0),
                y: back(to.1, from.1),
            }
        }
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

/// How long the pointer rests before an event of a drag that has `left`
/// events to post, itself among them: before each of the last two moves and
/// before the release. However the way to the first stop is laid out
/// (`travel`), these three are the last.
pub(super) const fn rest(left: usize) -> Option<Duration> {
    match left {
        3 => Some(BEGINS),
        1 | 2 => Some(ANSWERS),
        _ => None,
    }
}
