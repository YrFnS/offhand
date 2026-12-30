//! The lines that draw for the person: `circle #42 "Dark mode" red`, a shape
//! at a pixel or over an area of the picture, `box 100,200 400,350`, and a
//! text at no place of the window, `say "Saving the file"`.

use std::fmt;

use super::display::quote;
use super::parse::Args;
use crate::error::Error;
use crate::platform::Colour;

/// How a shape points at its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeKind {
    Circle,
    Box,
    Arrow,
    /// A thick line under it, as a marker pen leaves one.
    Highlight,
    /// Its text alone, beside the place.
    Note,
}

impl ShapeKind {
    pub const ALL: [Self; 5] = [
        Self::Circle,
        Self::Box,
        Self::Arrow,
        Self::Highlight,
        Self::Note,
    ];

    pub const fn word(self) -> &'static str {
        match self {
            Self::Circle => "circle",
            Self::Box => "box",
            Self::Arrow => "arrow",
            Self::Highlight => "highlight",
            Self::Note => "note",
        }
    }

    pub(super) fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.word() == word)
    }
}

/// Where a shape is. A pixel is one of the picture the session last sent of
/// its window, counted as `move 640,400` counts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Element(u32),
    Point(u32, u32),
    /// Between two pixels, which are corners of it.
    Area((u32, u32), (u32, u32)),
    /// `say`: on the person's screen, at no place of a window.
    Screen,
}

/// The word of the line that writes a text at no place of the window.
const SAY: &str = "say";

/// One shape at a place, with a text beside it where it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shape {
    pub kind: ShapeKind,
    pub at: Place,
    pub label: Option<String>,
    pub colour: Colour,
}

impl Shape {
    /// What follows the word of the line: the place, the text in quotes,
    /// which a note needs, and the colour.
    pub(super) fn read(kind: ShapeKind, args: &mut Args) -> Result<Self, Error> {
        let at = args.place()?;
        let label = match kind {
            ShapeKind::Note => Some(args.filled("the text of the note")?),
            ShapeKind::Circle | ShapeKind::Box | ShapeKind::Arrow | ShapeKind::Highlight => {
                args.optional_text()?
            }
        };
        Self::coloured(kind, at, label, args)
    }

    /// What follows `say`: the text, and the colour.
    pub(super) fn said(args: &mut Args) -> Result<Self, Error> {
        let text = args.filled("the text to show the person")?;
        Self::coloured(ShapeKind::Note, Place::Screen, Some(text), args)
    }

    fn coloured(
        kind: ShapeKind,
        at: Place,
        label: Option<String>,
        args: &mut Args,
    ) -> Result<Self, Error> {
        let colour = match args.optional_word()? {
            None => Colour::default(),
            Some(word) => {
                let named = Colour::ALL.into_iter().find(|one| one.word() == word);
                named.ok_or_else(|| {
                    let all = Colour::ALL.map(Colour::word).join(", ");
                    super::parse::invalid(format!("unknown colour `{word}`; use one of {all}"))
                })?
            }
        };
        Ok(Self {
            kind,
            at,
            label,
            colour,
        })
    }

    /// The first word of its line.
    pub const fn word(&self) -> &'static str {
        match self.at {
            Place::Screen => SAY,
            Place::Element(_) | Place::Point(..) | Place::Area(..) => self.kind.word(),
        }
    }

    /// The number of its element, where it is at one.
    pub const fn element(&self) -> Option<u32> {
        match self.at {
            Place::Element(id) => Some(id),
            Place::Point(..) | Place::Area(..) | Place::Screen => None,
        }
    }

    pub(super) const fn element_mut(&mut self) -> Option<&mut u32> {
        match &mut self.at {
            Place::Element(id) => Some(id),
            Place::Point(..) | Place::Area(..) | Place::Screen => None,
        }
    }

    /// The line, with its element as `called` says it.
    pub(super) fn line(
        &self,
        f: &mut fmt::Formatter<'_>,
        called: &dyn Fn(u32) -> String,
    ) -> fmt::Result {
        f.write_str(self.word())?;
        match self.at {
            Place::Element(id) => write!(f, " {}", called(id))?,
            Place::Point(x, y) => write!(f, " {x},{y}")?,
            Place::Area((x, y), (to_x, to_y)) => write!(f, " {x},{y} {to_x},{to_y}")?,
            Place::Screen => {}
        }
        if let Some(label) = &self.label {
            write!(f, " {}", quote(label))?;
        }
        if self.colour != Colour::default() {
            write!(f, " {}", self.colour.word())?;
        }
        Ok(())
    }
}
