//! The two looks at a point of a window: the strict one, which a click on a
//! point is judged by, and the one for the second press of a double click
//! (`said_at`), which takes an app at its word where the strict one gives none.
//!
//! Chromium names a button of its page right away, whose parent is not the
//! frame that was asked, and WebKitGTK names nothing at the container its page
//! is in, though the page itself does.

use std::cell::RefCell;
use std::time::Duration;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Role;
use offhand_core::platform::{ElementHandle, RawElement};

use crate::atspi::{self, Fact, Node};
use crate::bus::{Bus, read};
use crate::mapping::{PANEL, rectangle};
use crate::point_element::{DEPTH, answer, holds, next};
use crate::tree;

/// `ATSPI_ROLE_FILLER`, what a WebKitGTK view and the holder of its page are.
const FILLER: u32 = 20;

/// How long Chromium gets to ask its page what is at the point.
const SETTLES: Duration = Duration::from_millis(100);

/// The element at the point of the window whose frame is `frame`, by the look
/// that `said` chooses. An app that skips levels is then asked twice, a `pause`
/// apart: Chromium answers with what it knew, and only then asks its page.
pub(crate) fn look(
    bus: &mut Bus,
    frame: &Node,
    at: (i32, i32),
    limit: Duration,
    said: bool,
    pause: impl FnOnce(Duration),
) -> Result<Option<RawElement>, Error> {
    let (there, skipped) = once(bus, frame, at, limit, said)?;
    if !(said && skipped) {
        return Ok(there);
    }
    pause(SETTLES);
    once(bus, frame, at, limit, said).map(|(now, _)| now)
}

/// One look, and whether the app skipped levels.
fn once(
    bus: &mut Bus,
    frame: &Node,
    at: (i32, i32),
    limit: Duration,
    said: bool,
) -> Result<(Option<RawElement>, bool), Error> {
    // One call at a time, never two at once: the walk and the read take turns.
    let bus = RefCell::new(bus);
    let (mut moved, mut skipped) = ((0, 0), false);
    let step = |node: &Node| {
        let bus = &mut **bus.borrow_mut();
        let found = next(bus, node, at, &mut moved)?;
        if !said {
            return Ok(found);
        }
        let Some((child, parent)) = found else {
            let page = inside(bus, node, at)?;
            return Ok(page.map(|page| (page, Some(node.clone()))));
        };
        if parent.as_ref() == Some(node) || child.app != node.app || child == *node {
            return Ok(Some((child, parent)));
        }
        skipped = true;
        Ok(Some((child, Some(node.clone()))))
    };
    // No element's handle is acted through: core never does. The containers of
    // a WebKitGTK page give no state and no place.
    let mut last = None;
    let read = |mut line: Vec<Node>| {
        last = line.last().cloned();
        let whole = if said { line.len() - 1 } else { 0 };
        tree::read_chain(
            &mut bus.borrow_mut(),
            line.split_off(whole),
            ElementHandle(0),
        )
    };
    let mut there = answer(frame, at, limit, step, read)?;
    if let (true, Some(one), Some(node)) = (said, &there, last)
        && one.name.is_empty()
    {
        there = around(&mut bus.borrow_mut(), node)?.or(there);
    }
    Ok((there, skipped))
}

/// The nearest element around `node` that has a name, up to the page or the
/// window: a link around a text is what a press on the text acts on.
fn around(bus: &mut Bus, mut node: Node) -> Result<Option<RawElement>, Error> {
    for _ in 0..DEPTH {
        let call = atspi::parent(bus, &node)?;
        let said = bus.answers(&[call])?;
        let Some(parent) = said.first().and_then(|said| atspi::object(said, true)) else {
            return Ok(None);
        };
        let one = match tree::read_chain(bus, vec![parent.clone()], ElementHandle(0)) {
            Ok((one, _)) => one,
            Err(error) if error.code == ErrorCode::StaleRef => return Ok(None),
            Err(error) => return Err(error),
        };
        if matches!(one.role, Role::Document | Role::Window | Role::Dialog) {
            return Ok(None);
        }
        if !one.name.is_empty() {
            return Ok(Some(one));
        }
        node = parent;
    }
    Ok(None)
}

/// The one child of `node`, a container with no name, when it is at the point.
fn inside(bus: &mut Bus, node: &Node, (x, y): (i32, i32)) -> Result<Option<Node>, Error> {
    let asked = [
        atspi::ask(bus, node, Fact::ChildCount)?,
        atspi::ask(bus, node, Fact::Role)?,
        atspi::ask(bus, node, Fact::Name)?,
    ];
    let said = bus.answers(&asked)?;
    let nameless = atspi::held::<String>(&said[2]).is_some_and(|name| name.is_empty());
    let holder = matches!(read(&said[1]), Some(PANEL | FILLER));
    if !nameless || !holder || atspi::held::<i32>(&said[0]) != Some(1) {
        return Ok(None);
    }
    let call = atspi::ask(bus, node, Fact::Children)?;
    let child = bus.answers(&[call])?.iter().flat_map(atspi::nodes).next();
    let Some(child) = child else {
        return Ok(None);
    };
    let call = atspi::ask(bus, &child, Fact::Extents)?;
    let place = bus.answers(&[call])?.first().and_then(read);
    Ok(holds(place.and_then(rectangle), x, y).then_some(child))
}
