//! Reads the element tree below one accessible frame, level by level. A
//! level costs two trips to the bus however many elements it holds: one
//! asks every element of the level what it is (role, name, states,
//! interfaces, place), the other asks for its children and for its value.
//! The value is asked for second because the first answer says whether
//! there is one to ask for and whether it may be read: a password field's
//! is never asked for, and neither is that of anything inside one.
//!
//! The read stops at the number of elements the caller allows, and what
//! was read by then is the tree: the levels nearest the window whole, the
//! last one up to the count. An element met a second time is not read
//! again, so a tree that loops ends. One that says it manages its
//! descendants, as a table does, is first asked how many children it has,
//! and for the children only when they fit in what is left of the count:
//! such an element may count every cell it could ever show, and listing
//! them would take its app longer than any wait here lasts.
//!
//! AT-SPI has a cache interface that sends a whole app's tree in one
//! answer; GTK 3 no longer answers it (at-spi2-core 2.60 says the method
//! does not exist), so it is not used.
//!
//! An element may go away while the tree is read, and so may the app. The
//! first is left out, with what was below it: its app says it knows no
//! such object. The second ends the read with `io`, since what was read by
//! then is a part of the window and nothing would say so: the bus answers
//! for a connection that is gone, under a name of its own (`APP_GONE`).
//!
//! One element is read again by the same two questions (`read_one`), and
//! the one with the keyboard is found by the first trip of each level,
//! which says who is focused, and stops at the first level that has one
//! (`read_focused`). Neither reads children, and neither reads a value that
//! the tree would not: what the snapshot took for a password field stays
//! one (`Kept`), whatever its app says now. An element or an app that is
//! gone is `stale_ref` there, since the element is what was asked for.

use std::collections::HashSet;
use std::mem::take;
use std::ops::Range;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Bounds;
use offhand_core::platform::{ElementHandle, RawElement};

use crate::action_names;
use crate::atspi::{self, Fact, Node, value_fact, value_of};
use crate::bus::{Answer, Bus, read};
use crate::gone::{alone, answered, vanished};
use crate::mapping::{self, Facts};

/// What a later read of one element needs of the snapshot that gave its
/// handle out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Kept {
    pub(crate) node: Node,
    /// The snapshot took it for a password field or for a part of one.
    pub(crate) password: bool,
    /// The element it was listed under offers the Selection interface.
    pub(crate) parent_selects: bool,
}

/// What the first trip of a level asks of each element, in this order.
const WHAT: [Fact; 5] = [
    Fact::Role,
    Fact::Name,
    Fact::States,
    Fact::Interfaces,
    Fact::Extents,
];

/// One element as it was read.
struct Read {
    node: Node,
    facts: Facts,
    name: String,
    value: Option<String>,
    /// Where its children are in the list of what was read.
    children: Vec<usize>,
    /// Its app no longer knows it: it went away while the tree was read.
    gone: bool,
}

impl Read {
    fn new(node: Node, inside_password: bool) -> Self {
        Self {
            node,
            facts: Facts {
                inside_password,
                ..Facts::default()
            },
            name: String::new(),
            value: None,
            children: Vec::new(),
            gone: false,
        }
    }

    /// Takes what the first trip said of the element.
    fn describe(&mut self, said: &[Answer]) {
        let [role, name, states, interfaces, extents] = said else {
            return;
        };
        let Some(role) = read(role) else {
            self.gone = true;
            return;
        };
        self.facts.role = role;
        self.name = atspi::held(name).unwrap_or_default();
        self.facts.states = atspi::states(states);
        let interfaces: Vec<String> = read(interfaces).unwrap_or_default();
        self.facts.offer(&interfaces);
        self.facts.extents = read(extents);
    }
}

/// The tree below `frame`, the frame itself as its root, of `most`
/// elements at most, and what a later read of each element needs, in the
/// order of their handles. An element's handle is `next_handle` plus its
/// place in the order it was read in, parents before children; one that
/// went away while the tree was read has a handle and is not in the tree.
pub(crate) fn read_tree(
    bus: &mut Bus,
    frame: Node,
    most: usize,
    next_handle: &mut u64,
) -> Result<(RawElement, Vec<Kept>), Error> {
    let mut met = HashSet::from([frame.clone()]);
    let mut all = vec![Read::new(frame, false)];
    let mut level = 0..1;
    while !level.is_empty() {
        describe(bus, &mut all, level.clone())?;
        let below = all.len();
        open(bus, &mut all, level, most, &mut met, true)?;
        level = below..all.len();
    }
    let live = all.iter_mut().filter(|one| !one.gone);
    action_names::fill(
        bus,
        live.map(|one| (&one.node, &mut one.facts)).collect(),
        answered,
    )?;
    let first = *next_handle;
    *next_handle += all.len() as u64;
    let kept = all.iter().map(|one| Kept {
        node: one.node.clone(),
        password: one.facts.password(),
        parent_selects: one.facts.parent_selects,
    });
    let kept: Vec<Kept> = kept.collect();
    // From the last element to the first, so that each one's children are
    // built before it.
    let mut built: Vec<Option<RawElement>> = all.iter().map(|_| None).collect();
    for place in (0..all.len()).rev() {
        let one = &mut all[place];
        if one.gone {
            continue;
        }
        let children = take(&mut one.children).into_iter();
        let children = children.filter_map(|child| built[child].take()).collect();
        built[place] = Some(raw(one, ElementHandle(first + place as u64), children));
    }
    let tree = built.swap_remove(0).ok_or_else(|| {
        Error::new(
            ErrorCode::StaleRef,
            "the window's app no longer knows the window; list the windows again",
        )
    });
    Ok((tree?, kept))
}

/// `one` as core's element, with the `children` it was given.
fn raw(one: &mut Read, handle: ElementHandle, children: Vec<RawElement>) -> RawElement {
    RawElement {
        handle,
        role: mapping::role(one.facts.role),
        name: take(&mut one.name),
        value: take(&mut one.value).or(take(&mut one.facts.option)),
        state: one.facts.state(),
        bounds: one.facts.bounds(),
        capabilities: one.facts.capabilities(),
        children,
    }
}

/// Reads the value of `one`, which is already described, when it has one.
fn fill_value(bus: &mut Bus, one: &mut Read) -> Result<(), Error> {
    let Some(fact) = value_fact(&one.facts) else {
        return Ok(());
    };
    let asked = atspi::ask(bus, &one.node, fact)?;
    one.value = alone(bus, &[asked])?
        .first()
        .and_then(|said| value_of(fact, said));
    Ok(())
}

/// The first trip: what each element of `level` is.
fn describe(bus: &mut Bus, all: &mut [Read], level: Range<usize>) -> Result<(), Error> {
    let mut asked = Vec::new();
    for one in &all[level.clone()] {
        for fact in WHAT {
            asked.push(atspi::ask(bus, &one.node, fact)?);
        }
    }
    let answers = answered(bus, &asked)?;
    for (one, said) in all[level].iter_mut().zip(answers.chunks(WHAT.len())) {
        one.describe(said);
    }
    Ok(())
}

/// The second trip: the children of each element of `level`, which go to
/// the end of `all` until it holds `most`, and its value when `values`.
fn open(
    bus: &mut Bus,
    all: &mut Vec<Read>,
    level: Range<usize>,
    most: usize,
    met: &mut HashSet<Node>,
    values: bool,
) -> Result<(), Error> {
    let (mut asked, mut wanted) = (Vec::new(), Vec::new());
    for place in level {
        let one = &all[place];
        if one.gone {
            continue;
        }
        let children = if one.facts.manages_descendants() {
            Fact::ChildCount
        } else {
            Fact::Children
        };
        let value = values.then(|| value_fact(&one.facts)).flatten();
        for fact in [Some(children), value].into_iter().flatten() {
            asked.push(atspi::ask(bus, &one.node, fact)?);
            wanted.push((place, fact));
        }
    }
    let answers = answered(bus, &asked)?;
    // The elements that manage their descendants and have few enough.
    let mut counted = Vec::new();
    for ((place, fact), answer) in wanted.into_iter().zip(&answers) {
        match fact {
            Fact::Children => adopt(all, place, answer, most, met),
            Fact::ChildCount => {
                let left = most.saturating_sub(all.len());
                let fits = |count: i32| usize::try_from(count).is_ok_and(|count| count <= left);
                if atspi::held(answer).is_some_and(fits) {
                    counted.push(place);
                }
            }
            Fact::Text | Fact::Value => all[place].value = value_of(fact, answer),
            Fact::Role
            | Fact::Name
            | Fact::States
            | Fact::Interfaces
            | Fact::Extents
            | Fact::ActionCount => {}
        }
    }
    let mut asked = Vec::new();
    for &place in &counted {
        asked.push(atspi::ask(bus, &all[place].node, Fact::Children)?);
    }
    for (place, answer) in counted.into_iter().zip(&answered(bus, &asked)?) {
        adopt(all, place, answer, most, met);
    }
    Ok(())
}

/// Puts the children `answer` lists for the element at `place` at the end
/// of `all`, until it holds `most`.
fn adopt(all: &mut Vec<Read>, place: usize, answer: &Answer, most: usize, met: &mut HashSet<Node>) {
    let inside_password = all[place].facts.password();
    let parent_selects = all[place].facts.selection;
    for child in atspi::nodes(answer) {
        let next = all.len();
        if next < most && met.insert(child.clone()) {
            all[place].children.push(next);
            let mut read = Read::new(child, inside_password);
            read.facts.parent_selects = parent_selects;
            all.push(read);
        }
    }
}

/// `kept` as its app says it is now, with the names of its actions and no
/// value. `stale_ref` when its app no longer knows it, or answers for it
/// with no state.
fn fresh(bus: &mut Bus, kept: &Kept) -> Result<Read, Error> {
    let mut one = Read::new(kept.node.clone(), kept.password);
    one.facts.parent_selects = kept.parent_selects;
    let mut asked = Vec::new();
    for fact in WHAT {
        asked.push(atspi::ask(bus, &one.node, fact)?);
    }
    one.describe(&alone(bus, &asked)?);
    // GTK 3 still answers for a widget it destroyed, with no state at all;
    // a live element with none is neither enabled nor showing.
    if one.gone || one.facts.states == 0 {
        return Err(vanished());
    }
    action_names::fill(bus, vec![(&one.node, &mut one.facts)], alone)?;
    Ok(one)
}

/// What its app says of the element `kept` stands for as it is now, with
/// no value: what `act` decides by.
pub(crate) fn read_facts(bus: &mut Bus, kept: &Kept) -> Result<Facts, Error> {
    fresh(bus, kept).map(|one| one.facts)
}

/// The last of `chain`, a line of elements from a frame down, each the
/// parent of the next, as the snapshot would have read it (one inside a
/// password field stays one) and with no value, under `handle`; and the
/// place of each element of the chain. `stale_ref` when an element is
/// gone from its app, or answers for it with no state.
pub(crate) fn read_chain(
    bus: &mut Bus,
    chain: Vec<Node>,
    handle: ElementHandle,
) -> Result<(RawElement, Vec<Option<Bounds>>), Error> {
    let mut all: Vec<Read> = chain
        .into_iter()
        .map(|node| Read::new(node, false))
        .collect();
    let everyone = 0..all.len();
    describe(bus, &mut all, everyone)?;
    for place in 1..all.len() {
        let (inside_password, parent_selects) = (
            all[place - 1].facts.password(),
            all[place - 1].facts.selection,
        );
        all[place].facts.inside_password = inside_password;
        all[place].facts.parent_selects = parent_selects;
    }
    if all.iter().any(|one| one.gone || one.facts.states == 0) {
        return Err(vanished());
    }
    let places = all.iter().map(|one| one.facts.bounds()).collect();
    let last = all.last_mut().ok_or_else(vanished)?;
    action_names::fill(bus, vec![(&last.node, &mut last.facts)], alone)?;
    Ok((raw(last, handle, Vec::new()), places))
}

/// The element `kept` stands for as it is now, without its children, under
/// `handle`. `stale_ref` when its app no longer knows it, or answers for
/// it with no state.
pub(crate) fn read_one(
    bus: &mut Bus,
    kept: &Kept,
    handle: ElementHandle,
) -> Result<RawElement, Error> {
    let mut one = fresh(bus, kept)?;
    fill_value(bus, &mut one)?;
    Ok(raw(&mut one, handle, Vec::new()))
}

/// The element below `frame` that has the keyboard, without its children
/// and under `handle`, or None when none says it has. Of `most` elements
/// at most are looked at; the levels nearest the frame come first, and the
/// first level with a focused element decides, the first of that level
/// when it has several. No value is asked for, the found element's
/// neither: core judges it by what it is, and its text may be a document.
pub(crate) fn read_focused(
    bus: &mut Bus,
    frame: Node,
    most: usize,
    handle: ElementHandle,
) -> Result<Option<RawElement>, Error> {
    let mut met = HashSet::from([frame.clone()]);
    let mut all = vec![Read::new(frame, false)];
    let mut level = 0..1;
    while !level.is_empty() {
        describe(bus, &mut all, level.clone())?;
        if all[0].gone {
            return Err(vanished());
        }
        let focused = |one: &&Read| !one.gone && one.facts.state().focused;
        if let Some(place) = all[level.clone()].iter().position(|one| focused(&one)) {
            let one = &mut all[level.start + place];
            let names = vec![(&one.node, &mut one.facts)];
            action_names::fill(bus, names, alone)?;
            return Ok(Some(raw(one, handle, Vec::new())));
        }
        let below = all.len();
        open(bus, &mut all, level, most, &mut met, false)?;
        level = below..all.len();
    }
    Ok(None)
}
