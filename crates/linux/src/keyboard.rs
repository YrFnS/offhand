//! Which element of a window has the keyboard, and giving it to another.
//!
//! Two elements can say they have it: Chromium keeps the field of its page
//! that had it marked while its own address bar has it. Keys then go to
//! the address bar, which is nearer the frame.

use std::collections::HashSet;
use std::ops::Range;
use std::thread::sleep;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{ElementAction, ElementHandle, RawElement};

use crate::act::{self, LOOKS, PAUSE};
use crate::action_names;
use crate::atspi::{self, Node};
use crate::bus::Bus;
use crate::gone::{alone, vanished};
use crate::one::{Read, raw};
use crate::tree::{Kept, describe, open};

/// How many parents of an element are gone through.
const DEEP: usize = 100;

/// The element below `frame` that has the keyboard, without its children
/// and under `handle`, or None when none says it has. No value is asked
/// for, the found element's neither: core judges it by what it is, and its
/// text may be a document.
pub(crate) fn read_focused(
    bus: &mut Bus,
    frame: Node,
    most: usize,
    handle: ElementHandle,
) -> Result<Option<RawElement>, Error> {
    let Some(mut one) = holder(bus, frame, most)? else {
        return Ok(None);
    };
    action_names::fill(bus, vec![(&one.node, &mut one.facts)], alone)?;
    Ok(Some(raw(&mut one, handle, Vec::new())))
}

/// Of `most` elements at most are looked at; the levels nearest the frame
/// come first, and the first level with a focused element decides, the
/// first of that level when it has several.
fn holder(bus: &mut Bus, frame: Node, most: usize) -> Result<Option<Read>, Error> {
    let mut met = HashSet::from([frame.clone()]);
    let mut all = vec![Read::new(frame, false)];
    let mut level: Range<usize> = 0..1;
    while !level.is_empty() {
        describe(bus, &mut all, level.clone())?;
        if all[0].gone {
            return Err(vanished());
        }
        let focused = |one: &Read| !one.gone && one.facts.state().focused;
        if let Some(place) = all[level.clone()].iter().position(focused) {
            return Ok(Some(all.swap_remove(level.start + place)));
        }
        let below = all.len();
        open(bus, &mut all, level, most, &mut met, false)?;
        level = below..all.len();
    }
    Ok(None)
}

/// Gives the element `kept` of `frame` the keyboard. `active` is whether
/// the frame is the active window. An app answers before it has done it,
/// and the next line may type, so the element that had the keyboard is
/// looked at until it has it no more.
pub(crate) fn give(
    bus: &mut Bus,
    (frame, most): (&Node, usize),
    kept: &Kept,
    active: bool,
) -> Result<(), Error> {
    let now = |bus: &mut Bus| -> Result<Option<Node>, Error> {
        Ok(holder(bus, frame.clone(), most)?.map(|one| one.node))
    };
    let before = if active { now(bus)? } else { None };
    if before.as_ref() == Some(&kept.node) {
        return Ok(());
    }
    act::perform(bus, kept, &ElementAction::Focus, active)?;
    let Some(other) = before else {
        return Ok(());
    };
    for look in 0..LOOKS {
        if look > 0 {
            sleep(PAUSE);
        }
        if now(bus)?.as_ref() != Some(&other) {
            return Ok(());
        }
    }
    if holds(bus, &other, &kept.node)? {
        // A list says it has the keyboard along with its row.
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::Refused,
        "the app was asked to give the element the keyboard, and another one still has it",
    ))
}

/// Whether `node` is somewhere below `above`.
fn holds(bus: &mut Bus, above: &Node, node: &Node) -> Result<bool, Error> {
    let mut at = node.clone();
    for _ in 0..DEEP {
        let asked = atspi::parent(bus, &at)?;
        let answers = bus.answers(&[asked])?;
        let Some(parent) = answers.first().and_then(|said| atspi::object(said, true)) else {
            return Ok(false);
        };
        if parent == *above {
            return Ok(true);
        }
        at = parent;
    }
    Ok(false)
}
