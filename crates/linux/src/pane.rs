//! Where an element shows whose app gives its place wrong.
//!
//! LibreOffice 26 on GTK 3 leaves the height of the menu bar out of every
//! place in a document window, and a click on a cell went to one two rows
//! above it. It does so from when the window is laid out until the pointer
//! moves over it, and then gives them right. So how far a place is off is
//! worked out from the same answers as the place, when the tree is read
//! (`moved`) and each time one element of it is read again (`Pane`).

use offhand_core::error::Error;
use zbus::message::Message;

use crate::atspi::{self, Fact, Node};
use crate::bus::{Answer, Bus, read};

/// Left, top, width and height, in the pixels of the screen.
pub(crate) type Place = (i32, i32, i32, i32);

/// `ATSPI_ROLE_ROOT_PANE`.
pub(crate) const ROOT_PANE: u32 = 46;

/// How far from where it shows an app says an element is, which it says is
/// at `own`, when the element that holds it shows at `around` and is
/// `moved` itself.
///
/// The root pane of a LibreOffice window is as large as the panel it fills
/// and higher up by what its places leave out. The GTK parts inside, as the
/// name box, fill what holds them too, and say where they show.
pub(crate) fn moved(role: u32, own: Place, around: Place, moved: (i32, i32)) -> (i32, i32) {
    let fills = (own.2, own.3) == (around.2, around.3);
    let gap = (
        around.0.saturating_sub(own.0),
        around.1.saturating_sub(own.1),
    );
    if fills && (role == ROOT_PANE || gap == (0, 0)) {
        gap
    } else {
        moved
    }
}

/// `place` where it shows.
pub(crate) fn shown((x, y, width, height): Place, by: (i32, i32)) -> Place {
    (
        x.saturating_add(by.0),
        y.saturating_add(by.1),
        width,
        height,
    )
}

/// A root pane and the element it fills, as a tree was read: what says how
/// far off the place of an element below them is, when it is read again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pane {
    pub(crate) root: Node,
    pub(crate) holder: Node,
    /// How far off the pane was.
    pub(crate) moved: (i32, i32),
}

impl Pane {
    /// `calls`, which ask for one element, among those for the pane. Its
    /// place is asked for before and after, as the app may begin to give
    /// places right in between.
    pub(crate) fn ask(&self, bus: &mut Bus, calls: Vec<Message>) -> Result<Vec<Message>, Error> {
        let mut asked = vec![atspi::ask(bus, &self.root, Fact::Extents)?];
        asked.extend(calls);
        asked.push(atspi::ask(bus, &self.holder, Fact::Extents)?);
        asked.push(atspi::ask(bus, &self.root, Fact::Extents)?);
        Ok(asked)
    }

    /// How far off the places among the answers to `ask` are, and the
    /// answers for the element. None where they do not say it: the pane
    /// changed meanwhile, no longer fills its holder, or was right when the
    /// tree was read and is not now, since nothing told the GTK parts from
    /// the others then.
    pub(crate) fn now<'a>(&self, said: &'a [Answer]) -> Option<((i32, i32), &'a [Answer])> {
        let [before, one @ .., holder, after] = said else {
            return None;
        };
        let (own, around): (Place, Place) = (read(before)?, read(holder)?);
        let same = read(after) == Some(own) && (own.2, own.3) == (around.2, around.3);
        let moved = moved(ROOT_PANE, own, around, (0, 0));
        (same && (moved == (0, 0) || self.moved != (0, 0))).then_some((moved, one))
    }
}
