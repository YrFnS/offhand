//! What offhand draws over the person's desktop (`Platform::draw`): plain
//! rectangles in one colour each, and lines of text. What they mean is made in
//! core, so that each platform has as little to draw as can be.

use std::time::Duration;

use crate::config::Corner;
use crate::perception::Bounds;

/// A colour of a drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Colour {
    #[default]
    Red,
    Orange,
    Green,
    Blue,
}

impl Colour {
    pub const ALL: [Self; 4] = [Self::Red, Self::Orange, Self::Green, Self::Blue];

    /// Its name in a line that draws.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Red => "red",
            Self::Orange => "orange",
            Self::Green => "green",
            Self::Blue => "blue",
        }
    }

    /// Its red, green and blue. White text reads well on each.
    pub const fn rgb(self) -> [u8; 3] {
        match self {
            Self::Red => [0xc6, 0x28, 0x28],
            Self::Orange => [0xb3, 0x5a, 0x00],
            Self::Green => [0x1b, 0x7a, 0x2f],
            Self::Blue => [0x15, 0x5f, 0xb8],
        }
    }
}

/// Rectangles of the screen in one colour, which together make one form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Form {
    pub colour: Colour,
    pub parts: Vec<Bounds>,
}

/// Where the text of a label begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum At {
    /// Its upper left corner at this point of the screen, as far as the label
    /// then stays on it.
    Point(i32, i32),
    /// In a corner of the person's main display.
    Corner(Corner),
}

/// The widest the text of a label is drawn, in pixels of a display at 100
/// percent. A platform cuts what is wider, so with `marks.text_chars` it
/// bounds how much of the screen one text covers, whatever its letters are.
pub const WIDEST: u32 = 1200;

/// One line of white text on a ground of the colour. The text may be of the
/// screen or the model: a platform shows what it cannot draw as an escape,
/// and no more of it than `WIDEST`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    pub text: String,
    pub colour: Colour,
    pub at: At,
}

/// The part of a drawing that goes by itself: the platform takes it away
/// once it has stayed its time, also when nothing calls it again. It is what
/// an agent drew, and lies under the rest of the drawing, which is offhand's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Brief {
    pub forms: Vec<Form>,
    pub labels: Vec<Label>,
    /// How long it stays from when it is drawn.
    pub stays: Duration,
}

/// All that is drawn at one time.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Drawing {
    pub forms: Vec<Form>,
    pub labels: Vec<Label>,
    /// What goes by itself. The rest stays until the next drawing.
    pub brief: Option<Brief>,
}

impl Drawing {
    pub fn is_empty(&self) -> bool {
        self.all_forms().next().is_none() && self.all_labels().next().is_none()
    }

    /// Every form, in the order they are drawn in: those that go by
    /// themselves, and over them those that stay.
    pub fn all_forms(&self) -> impl Iterator<Item = &Form> {
        let brief = self.brief.iter().flat_map(|brief| &brief.forms);
        brief.chain(&self.forms)
    }

    /// Every label, in the order of `all_forms`.
    pub fn all_labels(&self) -> impl Iterator<Item = &Label> {
        let brief = self.brief.iter().flat_map(|brief| &brief.labels);
        brief.chain(&self.labels)
    }

    /// What is left of it once it has been drawn for `shown`: what stays,
    /// and what goes by itself for the rest of its time.
    #[must_use]
    pub fn left(&self, shown: Duration) -> Self {
        let brief = self.brief.clone().and_then(|brief| {
            let stays = brief
                .stays
                .checked_sub(shown)
                .filter(|left| !left.is_zero())?;
            Some(Brief { stays, ..brief })
        });
        Self {
            forms: self.forms.clone(),
            labels: self.labels.clone(),
            brief,
        }
    }
}

/// How thick the line of a form is, in pixels.
const LINE: i32 = 4;

/// The lines of a frame around `around`, just outside of it.
pub fn frame(around: Bounds) -> Vec<Bounds> {
    let (left, top) = (around.x - LINE, around.y - LINE);
    let thick = LINE.unsigned_abs();
    let (width, height) = (around.width + 2 * thick, around.height + 2 * thick);
    let part = |x, y, width, height| Bounds {
        x,
        y,
        width,
        height,
    };
    let (right, bottom) = (
        around.x.saturating_add_unsigned(around.width),
        around.y.saturating_add_unsigned(around.height),
    );
    vec![
        part(left, top, width, thick),
        part(left, bottom, width, thick),
        part(left, around.y, thick, around.height),
        part(right, around.y, thick, height - 2 * thick),
    ]
}
