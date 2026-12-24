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

use crate::atspi::{self, Fact, Node};
use crate::bus::{Bus, read};
use crate::mapping::PANEL;
use crate::pane::{self, Place};
use crate::stacking::overlap;

/// The most levels below the frame that are followed.
const DEPTH: usize = 64;

/// How long Chromium gets to ask its page what is at the point.
const SETTLES: Duration = Duration::from_millis(100);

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

/// The element among `node`'s own that its app says is at the point (`x`,
/// `y`) of the screen, and that one's parent, as its app says it: a step
/// of `descend`. `moved` is how far from where it shows the app says `node`
/// is, and then how far the element found is (`pane::moved`).
pub(crate) fn next(
    bus: &mut Bus,
    node: &Node,
    (x, y): (i32, i32),
    moved: &mut (i32, i32),
) -> Result<Option<(Node, Option<Node>)>, Error> {
    let (x, y) = (x.saturating_sub(moved.0), y.saturating_sub(moved.1));
    let call = atspi::at_point(bus, node, x, y)?;
    let said = bus.answers(&[call])?;
    let named = said.first().and_then(|said| atspi::object(said, false));
    let child = match named.filter(|child| child != node) {
        Some(child) => child,
        None => match filling(bus, node, *moved)? {
            Some(child) => child,
            None => return Ok(None),
        },
    };
    let asked = [
        atspi::parent(bus, &child)?,
        atspi::ask(bus, &child, Fact::Role)?,
        atspi::ask(bus, &child, Fact::Extents)?,
        atspi::ask(bus, node, Fact::Extents)?,
    ];
    let said = bus.answers(&asked)?;
    if let (Some(role), Some(own), Some(around)) = (read(&said[1]), read(&said[2]), read(&said[3]))
    {
        *moved = pane::moved(role, own, pane::shown(around, *moved), *moved);
    }
    Ok(Some((child, atspi::object(&said[0], true))))
}

/// `found`, a step from `node`, for a look that only stops a press (`said_at`):
/// an element of the same app counts as the one below. Chromium names a button
/// of its page right away, whose parent is not the frame that was asked.
pub(crate) fn skipped(node: &Node, (child, parent): (Node, Option<Node>)) -> (Node, Option<Node>) {
    let own = child.app == node.app;
    (child, if own { Some(node.clone()) } else { parent })
}

/// What `look` finds, and whether the app skipped levels. For `said_at` such an
/// app, Chromium, is asked twice, `SETTLES` apart: it answers with what it knew
/// of the point, and only then asks its page.
pub(crate) fn settled<T>(
    said: bool,
    pause: impl FnOnce(Duration),
    mut look: impl FnMut() -> Result<(T, bool), Error>,
) -> Result<T, Error> {
    let (first, jumped) = look()?;
    if !(said && jumped) {
        return Ok(first);
    }
    pause(SETTLES);
    look().map(|(now, _)| now)
}

/// The one child of `node`, a panel with no name, when it shows exactly
/// where the panel does. So is a GTK part inside a panel of LibreOffice, as
/// its sidebar, and the panel names nothing at a point of it. An element of
/// another role or with a name says itself what a press there is judged by.
fn filling(bus: &mut Bus, node: &Node, moved: (i32, i32)) -> Result<Option<Node>, Error> {
    let asked = [
        atspi::ask(bus, node, Fact::ChildCount)?,
        atspi::ask(bus, node, Fact::Extents)?,
        atspi::ask(bus, node, Fact::Role)?,
        atspi::ask(bus, node, Fact::Name)?,
    ];
    let said = bus.answers(&asked)?;
    let nameless = atspi::held::<String>(&said[3]).is_some_and(|name| name.is_empty());
    // A table may count more children than an app can list.
    if !nameless || read(&said[2]) != Some(PANEL) || atspi::held::<i32>(&said[0]) != Some(1) {
        return Ok(None);
    }
    let call = atspi::ask(bus, node, Fact::Children)?;
    let child = bus.answers(&[call])?.iter().flat_map(atspi::nodes).next();
    let Some(child) = child else {
        return Ok(None);
    };
    let call = atspi::ask(bus, &child, Fact::Extents)?;
    let own = bus.answers(&[call])?.first().and_then(read::<Place>);
    let around = read(&said[1]).map(|around| pane::shown(around, moved));
    Ok((own.is_some() && own == around).then_some(child))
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
