//! One element as a trip to the bus found it, on its way to core's.

use std::mem::take;
use std::sync::Arc;

use offhand_core::platform::{ElementHandle, RawElement};

use crate::atspi::{self, Fact, Node};
use crate::bus::{Answer, read};
use crate::mapping::{self, Facts};
use crate::pane::{Pane, Place, ROOT_PANE, moved, shown};
use crate::said::plain;

/// What the first trip of a level asks of each element, in this order.
pub(crate) const WHAT: [Fact; 5] = [
    Fact::Role,
    Fact::Name,
    Fact::States,
    Fact::Interfaces,
    Fact::Extents,
];

/// One element as it was read.
pub(crate) struct Read {
    pub(crate) node: Node,
    pub(crate) facts: Facts,
    pub(crate) name: String,
    pub(crate) value: Option<String>,
    /// Where its children are in the list of what was read.
    pub(crate) children: Vec<usize>,
    /// Its app no longer knows it: it went away while the tree was read.
    pub(crate) gone: bool,
    /// Not all of its children are among what was read: there was no room.
    pub(crate) cut: bool,
    /// Its text is asked for after the rest (`said::texts`).
    pub(crate) reads_text: bool,
    /// It is a cell of a table of which only the part in view is read.
    pub(crate) in_part: bool,
    /// Where the element that holds it is in the list of what was read.
    pub(crate) holder: usize,
    /// Where that one shows.
    pub(crate) around: Option<Place>,
    /// How far from where it shows its app says it is (`moved`), and until
    /// it is described how far the element that holds it is.
    pub(crate) moved: (i32, i32),
    /// The root pane that says how far, when one does.
    pub(crate) pane: Option<Arc<Pane>>,
}

impl Read {
    pub(crate) fn new(node: Node, inside_password: bool) -> Self {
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
            cut: false,
            reads_text: false,
            in_part: false,
            holder: 0,
            around: None,
            moved: (0, 0),
            pane: None,
        }
    }

    /// Takes from `holder`, which is described, what a place depends on.
    pub(crate) fn held_by(&mut self, holder: &Self) {
        self.around = holder.facts.extents;
        self.moved = holder.moved;
        self.pane.clone_from(&holder.pane);
    }

    /// What it says of the places below it, when it is a root pane that
    /// fills `holder`, the element that holds it.
    pub(crate) fn fills(&self, holder: &Self) -> Option<Pane> {
        let place = self.facts.extents.filter(|_| self.facts.role == ROOT_PANE);
        (place.is_some() && place == self.around).then(|| Pane {
            root: self.node.clone(),
            holder: holder.node.clone(),
            moved: self.moved,
        })
    }

    /// Puts the place its app says it is at where it shows.
    pub(crate) fn settle(&mut self) {
        if let Some((own, around)) = self.facts.extents.zip(self.around) {
            let by = moved(self.facts.role, own, around, self.moved);
            if by != self.moved {
                // A GTK part: its own word is right from here down.
                (self.moved, self.pane) = (by, None);
            }
        }
        self.facts.extents = self.facts.extents.map(|own| shown(own, self.moved));
    }

    /// An empty cell of a table read in part, with nothing in it as a box
    /// to check, and not the one in use.
    pub(crate) fn is_blank(&self) -> bool {
        let state = self.facts.state();
        let in_use = state.focused || state.selected == Some(true);
        self.in_part && !in_use && self.children.is_empty() && self.value.as_deref() == Some("")
    }

    /// Takes what the first trip said of the element, without its place
    /// where its app gives none on the screen (`frame`), as `placeless`
    /// says.
    pub(crate) fn describe(&mut self, said: &[Answer], placeless: bool) {
        let [role, name, states, interfaces, extents] = said else {
            return;
        };
        let Some(role) = read(role) else {
            self.gone = true;
            return;
        };
        self.facts.role = role;
        self.name = plain(atspi::held(name).unwrap_or_default());
        self.facts.states = atspi::states(states);
        let interfaces: Vec<String> = read(interfaces).unwrap_or_default();
        self.facts.offer(&interfaces);
        self.facts.extents = read::<Place>(extents).filter(|_| !placeless);
        self.settle();
    }
}

/// `one` as core's element, with the `children` it was given.
pub(crate) fn raw(one: &mut Read, handle: ElementHandle, children: Vec<RawElement>) -> RawElement {
    // GTK names a cell after its text.
    let named = |text: &String| one.facts.is_cell() && *text == one.name;
    let value = one.value.take_if(|text| !named(text));
    RawElement {
        handle,
        identity: Some(RawElement::identity_of(&one.node)),
        role: mapping::listed(one.facts.role, &one.name),
        name: take(&mut one.name),
        value: value.or(take(&mut one.facts.option)),
        state: one.facts.state(),
        bounds: one.facts.bounds(),
        capabilities: one.facts.capabilities(),
        children,
    }
}
