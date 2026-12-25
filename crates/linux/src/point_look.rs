//! The two looks at a point of a window: the strict one, which a click on a
//! point is judged by, and the one for the second press of a double click
//! (`said_at`), which takes an app at its word where the strict one gives none.
//!
//! Chromium names a button of its page right away, whose parent is not the
//! frame that was asked, and WebKitGTK names nothing at the container its page
//! is in, though the page itself does.

use std::cell::RefCell;
use std::time::Duration;

use offhand_core::error::Error;
use offhand_core::perception::Role;
use offhand_core::platform::{ElementHandle, RawElement};

use crate::atspi::{self, Fact, Node};
use crate::bus::{Bus, read};
use crate::mapping::{self, PANEL, rectangle};
use crate::point_element::{DEPTH, answer, holds, next};
use crate::tree;

/// `ATSPI_ROLE_FILLER`, what a WebKitGTK view and the holder of its page are.
const FILLER: u32 = 20;

/// How long Chromium gets to ask its page what is at the point.
const SETTLES: Duration = Duration::from_millis(100);

/// What is at the point of the window whose frame is `frame`, by the look that
/// `said` chooses: the strict one gives one element at most, the other gives
/// what is around it too (`with_around`). An app that skips levels is then
/// asked twice, a `pause` apart: Chromium answers with what it knew, and only
/// then asks its page.
pub(crate) fn look(
    bus: &mut Bus,
    frame: &Node,
    at: (i32, i32),
    limit: Duration,
    said: bool,
    pause: impl FnOnce(Duration),
) -> Result<Vec<RawElement>, Error> {
    let (mut there, skipped) = once(bus, frame, at, limit, said)?;
    if said && skipped {
        pause(SETTLES);
        there = once(bus, frame, at, limit, said)?.0;
    }
    match there {
        Some((one, node)) if said => with_around(bus, one, node),
        there => Ok(there.into_iter().map(|(one, _)| one).collect()),
    }
}

/// One look, and whether the app skipped levels.
fn once(
    bus: &mut Bus,
    frame: &Node,
    at: (i32, i32),
    limit: Duration,
    said: bool,
) -> Result<(Option<(RawElement, Node)>, bool), Error> {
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
    let there = answer(frame, at, limit, step, read)?;
    Ok((there.zip(last), skipped))
}

/// `one`, the element at `node`, and after it all that is around it and has a
/// name, up to the page or the window, by role and name alone: a press on a
/// picture "Visa" acts on the link "Pay now" around it, and not every app says
/// of an element that it is pressed. Nothing at all when one of them went away.
fn with_around(bus: &mut Bus, one: RawElement, mut node: Node) -> Result<Vec<RawElement>, Error> {
    let ends = |role| matches!(role, Role::Document | Role::Window | Role::Dialog);
    let mut role = one.role;
    let mut all = vec![one];
    for _ in 0..DEPTH {
        if ends(role) {
            break;
        }
        let call = atspi::parent(bus, &node)?;
        let said = bus.answers(&[call])?;
        let Some(parent) = said.first().and_then(|said| atspi::object(said, true)) else {
            break;
        };
        node = parent;
        let asked = [
            atspi::ask(bus, &node, Fact::Role)?,
            atspi::ask(bus, &node, Fact::Name)?,
        ];
        let said = bus.answers(&asked)?;
        let (Some(kind), Some(name)) = (read(&said[0]), atspi::held::<String>(&said[1])) else {
            return Ok(Vec::new());
        };
        role = mapping::listed(kind, &name);
        if !name.is_empty() && !ends(role) {
            let mut around = RawElement::new(ElementHandle(0), role, name);
            around.identity = Some(RawElement::identity_of(&node));
            all.push(around);
        }
    }
    Ok(all)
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
