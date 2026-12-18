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

use std::collections::HashSet;
use std::mem::take;
use std::ops::Range;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{ElementHandle, RawElement};
use zbus::message::Message;

use crate::atspi::{self, Fact, Node};
use crate::bus::{Answer, Bus, read};
use crate::mapping::{self, Facts, Held};

/// The errors a bus answers a call with in place of a connection that is
/// no longer on it: one that left before the call came, by the name
/// `dbus-daemon` and the name `dbus-broker` give that, and one that left
/// without answering.
pub(crate) const APP_GONE: [&str; 3] = [
    "org.freedesktop.DBus.Error.ServiceUnknown",
    "org.freedesktop.DBus.Error.NameHasNoOwner",
    "org.freedesktop.DBus.Error.NoReply",
];

/// The answers to `calls`, each to an element of the tree. An app that
/// left the bus is an `io` error, whichever element was its.
fn answered(bus: &mut Bus, calls: &[Message]) -> Result<Vec<Answer>, Error> {
    let answers = bus.answers(calls)?;
    let gone = |answer: &Answer| {
        let refused = answer.as_ref().err();
        refused.is_some_and(|refusal| APP_GONE.contains(&refusal.name.as_str()))
    };
    if answers.iter().any(gone) {
        return Err(Error::new(
            ErrorCode::Io,
            "the window's app went away while the window was read, so what was read of it is \
             not the whole window",
        ));
    }
    Ok(answers)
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
/// elements at most. An element's handle is `next_handle` plus its place
/// in the order it was read in, parents before children.
pub(crate) fn read_tree(
    bus: &mut Bus,
    frame: Node,
    most: usize,
    next_handle: &mut u64,
) -> Result<RawElement, Error> {
    let mut met = HashSet::from([frame.clone()]);
    let mut all = vec![Read::new(frame, false)];
    let mut level = 0..1;
    while !level.is_empty() {
        describe(bus, &mut all, level.clone())?;
        let below = all.len();
        open(bus, &mut all, level, most, &mut met)?;
        level = below..all.len();
    }
    let first = *next_handle;
    *next_handle += all.len() as u64;
    // From the last element to the first, so that each one's children are
    // built before it.
    let mut built: Vec<Option<RawElement>> = all.iter().map(|_| None).collect();
    for place in (0..all.len()).rev() {
        let one = &mut all[place];
        if one.gone {
            continue;
        }
        let children = take(&mut one.children).into_iter();
        built[place] = Some(RawElement {
            handle: ElementHandle(first + place as u64),
            role: mapping::role(one.facts.role),
            name: take(&mut one.name),
            value: take(&mut one.value),
            state: one.facts.state(),
            bounds: one.facts.bounds(),
            capabilities: one.facts.capabilities(),
            children: children.filter_map(|child| built[child].take()).collect(),
        });
    }
    built.swap_remove(0).ok_or_else(|| {
        Error::new(
            ErrorCode::StaleRef,
            "the window's app no longer knows the window; list the windows again",
        )
    })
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
/// the end of `all` until it holds `most`, and its value.
fn open(
    bus: &mut Bus,
    all: &mut Vec<Read>,
    level: Range<usize>,
    most: usize,
    met: &mut HashSet<Node>,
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
        let value = match one.facts.held() {
            Held::Text => Some(Fact::Text),
            Held::Number => Some(Fact::Value),
            Held::Nothing => None,
        };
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
            Fact::Text => all[place].value = read(answer),
            Fact::Value => {
                all[place].value = atspi::held::<f64>(answer).map(|held| held.to_string());
            }
            Fact::Role | Fact::Name | Fact::States | Fact::Interfaces | Fact::Extents => {}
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
    for child in atspi::nodes(answer) {
        let next = all.len();
        if next < most && met.insert(child.clone()) {
            all[place].children.push(next);
            all.push(Read::new(child, inside_password));
        }
    }
}
