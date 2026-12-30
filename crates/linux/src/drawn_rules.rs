//! The rules of a drawing that need no server: which of its windows show now,
//! and what one line of a text holds.
//!
//! While a question of any offhand shows on the display (`window_list::asked`),
//! no window of a drawing is mapped, and none is mapped anew: a drawing holds
//! what an agent wrote, and the question is offhand's own. They are mapped
//! again once no question shows, without those that had their time meanwhile.
//! Every drawing looks for itself, every `LOOK`, so this holds for each
//! offhand on the display and for each session of one, whichever of them asks.
//! A question does not wait for that look: it unmaps every window of a drawing
//! itself before it shows (`overlay::hide_drawings`), and the look of each
//! drawing maps its own again once that question is gone.

use std::time::{Duration, Instant};

use offhand_core::platform::WIDEST;
use x11rb::protocol::xproto::Window as Id;

use crate::dialog_order::{drawn, pieces};
use crate::dialog_text::units;

/// How often a drawing looks: for a question, and for the end of what goes by
/// itself.
pub(crate) const LOOK: Duration = Duration::from_millis(100);

/// The most questions the root is read to name (`noted`).
pub(crate) const NOTED: u32 = 64;

/// What the root names once the question `question` opens: the questions it
/// named that are open still, as `was` says of each, and then this one. So a
/// drawing is back only once no question that unmapped drawings shows, in
/// whatever order they close. One that closed is named no longer, and of
/// more than `NOTED` the newest stay.
pub(crate) fn noted(was: &[(Id, bool)], question: Id) -> Vec<Id> {
    let open = was.iter().filter(|(id, open)| *open && *id != question);
    let mut noted: Vec<Id> = open.map(|(id, _)| *id).collect();
    noted.push(question);
    let most = usize::try_from(NOTED).unwrap_or(usize::MAX);
    noted.split_off(noted.len().saturating_sub(most))
}

/// The windows of a drawing, as the thread that draws it and the thread that
/// keeps it both know them.
#[derive(Debug, Default)]
pub(crate) struct Kept {
    /// All of them, those that go by themselves first.
    all: Vec<Id>,
    /// How many of them go by themselves, and when.
    brief: usize,
    over: Option<Instant>,
    /// Whether a question showed at the last look, so that none is mapped.
    asked: bool,
    /// Whether the last look could not be done.
    blind: bool,
}

/// What one look has the server do.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Looked {
    /// Destroyed: their time is over.
    pub(crate) gone: Vec<Id>,
    /// Unmapped: a question shows.
    pub(crate) hidden: Vec<Id>,
    /// Mapped again: no question shows any more.
    pub(crate) shown: Vec<Id>,
}

impl Kept {
    /// The windows of a new drawing, in the place of those before: `all`, the
    /// first `brief` of which go at `over`, and none of which is mapped where
    /// a question was `asked`.
    pub(crate) fn takes(&mut self, all: Vec<Id>, brief: usize, over: Option<Instant>, asked: bool) {
        (self.all, self.brief, self.over, self.asked) = (all, brief, over, asked);
    }

    /// All of its windows.
    pub(crate) fn all(&self) -> &[Id] {
        &self.all
    }

    /// Whether the thread that keeps the drawing could not do its last look.
    /// What goes by itself is not drawn then: nothing would end it.
    pub(crate) const fn blind(&self) -> bool {
        self.blind
    }

    /// A look could not be done.
    pub(crate) const fn missed(&mut self) {
        self.blind = true;
    }

    /// One look at `now`, with `asked` saying whether a question shows, and
    /// `hid` whether one unmapped a window of this drawing itself, which may
    /// be a question no look of this drawing saw. It changes nothing here:
    /// `did` does, once the server has done it, so what one look could not do
    /// the next one asks again.
    pub(crate) fn looks(&self, asked: bool, hid: bool, now: Instant) -> Looked {
        let over = self.over.is_some_and(|over| now >= over);
        let brief = if over {
            self.brief.min(self.all.len())
        } else {
            0
        };
        let (gone, stay) = self.all.split_at(brief);
        let (mut hidden, mut shown) = (Vec::new(), Vec::new());
        if asked {
            // At every look: a picture maps again what it put aside.
            hidden = stay.to_vec();
        } else if self.asked || hid {
            shown = stay.to_vec();
        }
        Looked {
            gone: gone.to_vec(),
            hidden,
            shown,
        }
    }

    /// The server has done what the look with `asked` gave as `looked`.
    pub(crate) fn did(&mut self, looked: &Looked, asked: bool) {
        if !looked.gone.is_empty() {
            self.all.retain(|id| !looked.gone.contains(id));
            (self.brief, self.over) = (0, None);
        }
        (self.asked, self.blind) = (asked, false);
    }
}

/// The one line that is drawn for the `text` of a label, as the units of the
/// font. A line break is written as its escape, as is every character that
/// `dialog_text` does not draw as itself, so nothing in the text ends the
/// line, reorders it or hides in it; and what is wider than `WIDEST` by
/// `width` is cut where the line is full, in a word too, and never in an
/// escape.
pub(crate) fn line(
    text: &str,
    covers: &dyn Fn(char) -> bool,
    width: &dyn Fn(u16) -> i32,
) -> Vec<u16> {
    let text = text.replace('\n', "\\u{a}");
    let widest = i32::try_from(WIDEST).unwrap_or(i32::MAX);
    let units = units(&text, covers).into_iter().next().unwrap_or_default();
    let pieces = pieces(&units);
    let mut used = 0;
    let fit = pieces.iter().take_while(|(units, _)| {
        used += units.iter().map(|unit| width(*unit)).sum::<i32>();
        used <= widest
    });
    let fit = fit.count();
    drawn(&pieces[..fit])
}
