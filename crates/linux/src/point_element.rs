//! The element of a window at a screen point, asked of its app over the
//! accessibility bus. The app is asked through the Component interface
//! (`GetAccessibleAtPoint`, screen coordinates) first of the frame and then
//! of each answer, down to the deepest element: an element that answers
//! with itself, or with nothing, is the deepest.
//!
//! What the app says is checked, not trusted. Each answer must name an
//! element whose parent, as the app says again, is the one asked, so that
//! the line is one of the frame's own and an element of another window or
//! another app is none; it must not loop, nor go deeper than `DEPTH`; and
//! every element of the line, as it is read afterwards, must have a place
//! that holds the point. A line that fails any of it is no answer (None).
//! So is one that ends at the frame itself: an app that does not implement
//! the call answers with nothing or with the frame, and what the point is
//! on then is not known, a button or the window's background alike.
//! Nothing here reads a value, and the element is read as the snapshot
//! reads it, so a password field stays one.

use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Bounds;
use offhand_core::platform::RawElement;

use crate::atspi::Node;
use crate::stacking::overlap;

/// The most levels below the frame that are followed.
const DEPTH: usize = 64;

/// The line of elements from `frame` down to the deepest that `step` says
/// holds the point, the frame first, within `limit` in all (an `io` error
/// past it, the one a bus gives for an app that does not answer); None when the line is not one of the
/// frame's own or ends at the frame. `step` asks an element which element
/// of its own is at the point, and answers it with that element's parent.
pub(crate) fn descend(
    frame: &Node,
    limit: Duration,
    mut step: impl FnMut(&Node) -> Result<Option<(Node, Option<Node>)>, Error>,
) -> Result<Option<Vec<Node>>, Error> {
    let mut line = vec![frame.clone()];
    let began = Instant::now();
    for _ in 0..DEPTH {
        // One wait for the whole walk, as long as one call may take.
        if began.elapsed() > limit {
            return Err(Error::new(
                ErrorCode::Io,
                "the window's app did not name the element at the point in time",
            ));
        }
        let last = line.last().expect("the line holds the frame");
        let Some((child, parent)) = step(last)? else {
            return Ok((line.len() > 1).then_some(line));
        };
        if child == *last {
            return Ok((line.len() > 1).then_some(line));
        }
        if parent.as_ref() != Some(last) || line.contains(&child) {
            return Ok(None);
        }
        line.push(child);
    }
    Ok(None)
}

/// Whether `place`, the bounds an element reports, holds the point.
pub(crate) fn holds(place: Option<Bounds>, x: i32, y: i32) -> bool {
    let point = Bounds {
        x,
        y,
        width: 1,
        height: 1,
    };
    place.is_some_and(|place| overlap(place, point).is_some())
}

/// The element at the point (`x`, `y`) of the window whose frame is
/// `frame`: the last of the line `step` leads down to (`descend`), read
/// by `read` together with the place of each element of the line. None
/// where the line is none, where an element of it is gone from its app, or
/// where any element of it has no place that holds the point.
pub(crate) fn answer(
    frame: &Node,
    (x, y): (i32, i32),
    limit: Duration,
    step: impl FnMut(&Node) -> Result<Option<(Node, Option<Node>)>, Error>,
    read: impl FnOnce(Vec<Node>) -> Result<(RawElement, Vec<Option<Bounds>>), Error>,
) -> Result<Option<RawElement>, Error> {
    let Some(line) = descend(frame, limit, step)? else {
        return Ok(None);
    };
    match read(line) {
        Ok((element, places)) if places.iter().all(|place| holds(*place, x, y)) => {
            Ok(Some(element))
        }
        Ok(_) => Ok(None),
        Err(error) if error.code == ErrorCode::StaleRef => Ok(None),
        Err(error) => Err(error),
    }
}
