//! Which element of a window has the keyboard, and giving it to another.
//!
//! An element's own word for it is not enough: Chromium keeps the field of
//! a page marked as focused while its address bar has the keyboard, and
//! what is typed then goes to the bar. So what is inside a web page is
//! believed only when nothing outside the pages says that it has it, at
//! whatever depth the two are. Where several are left, as with two pages
//! in one window, nothing tells which of them gets the keys, and none is
//! given: a `type` or `key` line is then refused.

use std::collections::HashSet;
use std::thread::sleep;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{ElementAction, ElementHandle, RawElement};

use crate::act::{self, LOOKS, PAUSE};
use crate::action_names;
use crate::atspi::{self, Node};
use crate::bus::Bus;
use crate::gone::{alone, vanished};
use crate::mapping::WEB_PAGE;
use crate::one::{Read, raw};
use crate::tree::{Kept, describe, open, read_facts};

/// How many parents of an element are gone through.
const DEEP: usize = 100;

/// The element below `frame` that has the keyboard, without its children
/// and under `handle`, or None when none says it has. `refused` when
/// several say so and nothing tells which it is. No value is asked for,
/// the found element's neither: core judges it by what it is, and its text
/// may be a document.
pub(crate) fn read_focused(
    bus: &mut Bus,
    frame: Node,
    most: usize,
    handle: ElementHandle,
) -> Result<Option<RawElement>, Error> {
    let mut said = claims(bus, &frame, most)?;
    let one = match said.as_mut_slice() {
        [] => return Ok(None),
        [one] => one,
        [_, _, ..] => {
            return Err(Error::new(
                ErrorCode::Refused,
                "several elements of the window say that they have the keyboard, as when it \
                 shows two web pages, and nothing tells which of them gets the keys",
            ));
        }
    };
    action_names::fill(bus, vec![(&one.node, &mut one.facts)], alone)?;
    Ok(Some(raw(one, handle, Vec::new())))
}

/// The elements below `frame` that say they have the keyboard and may have
/// it: the ones outside the web pages, or those of each page when there
/// are none. Of `most` elements at most are looked at.
fn claims(bus: &mut Bus, frame: &Node, most: usize) -> Result<Vec<Read>, Error> {
    let mut met = HashSet::from([frame.clone()]);
    let mut all = vec![Read::new(frame.clone(), false)];
    describe(bus, &mut all, 0..1)?;
    if all[0].gone {
        return Err(vanished());
    }
    let mut said = nearest(bus, &mut all, &mut met, (0, most), false)?;
    if said.is_empty() {
        let pages = (0..all.len()).filter(|&at| all[at].facts.role == WEB_PAGE);
        for page in pages.collect::<Vec<_>>() {
            said.extend(nearest(bus, &mut all, &mut met, (page, most), true)?);
        }
    }
    let all = all.into_iter().enumerate();
    Ok(all
        .filter_map(|(at, one)| said.contains(&at).then_some(one))
        .collect())
}

/// The places in `all` of the elements that say they have the keyboard, on
/// the first level from the one at `top` down that has any. A web page and
/// what is in it are passed over unless `pages`.
fn nearest(
    bus: &mut Bus,
    all: &mut Vec<Read>,
    met: &mut HashSet<Node>,
    (top, most): (usize, usize),
    pages: bool,
) -> Result<Vec<usize>, Error> {
    let mut level = top..top + 1;
    loop {
        let looked = |at: &usize| !all[*at].gone && (pages || all[*at].facts.role != WEB_PAGE);
        let here: Vec<usize> = level.filter(looked).collect();
        let focused = |at: &usize| all[*at].facts.state().focused;
        let said: Vec<usize> = here.iter().copied().filter(focused).collect();
        if here.is_empty() || !said.is_empty() {
            return Ok(said);
        }
        let below = all.len();
        open(bus, all, here, most, met, false)?;
        level = below..all.len();
        describe(bus, all, level.clone())?;
    }
}

/// Gives the element `kept` of `frame` the keyboard, and is done only once
/// it has it: the next line may type. `active` is whether the frame is the
/// active window. One that has it already is let be, as GTK would select
/// its text. An app answers before it has done it, so the window is looked
/// at a few times.
pub(crate) fn give(
    bus: &mut Bus,
    (frame, most): (&Node, usize),
    kept: &Kept,
    active: bool,
) -> Result<(), Error> {
    if active && has_it(bus, (frame, most), kept, false)? {
        return Ok(());
    }
    act::perform(bus, kept, &ElementAction::Focus, active)?;
    for look in 0..LOOKS {
        if look > 0 {
            sleep(PAUSE);
        }
        if has_it(bus, (frame, most), kept, true)? {
            return Ok(());
        }
    }
    Err(Error::new(
        ErrorCode::Refused,
        "the app was asked to give the element the keyboard, and by what the window says the \
         element does not have it, so what is typed now would go elsewhere; click it instead",
    ))
}

/// Whether `kept` has the keyboard, or with `inside` a part of it.
fn has_it(
    bus: &mut Bus,
    (frame, most): (&Node, usize),
    kept: &Kept,
    inside: bool,
) -> Result<bool, Error> {
    let said = claims(bus, frame, most)?;
    let [one] = said.as_slice() else {
        return Ok(false);
    };
    if one.node == kept.node {
        return Ok(true);
    }
    // A list says that it has it along with its row.
    let along = read_facts(bus, kept)?.state().focused && holds(bus, &one.node, &kept.node)?;
    // The field of a date gives it to the day in it.
    Ok(along || inside && holds(bus, &kept.node, &one.node)?)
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
