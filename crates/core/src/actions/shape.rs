//! The lines that draw for the person: `circle #42 "Dark mode" red`.

use std::fmt;

use super::display::quote;
use super::parse::Args;
use crate::error::Error;
use crate::platform::Colour;

/// The most characters of the text beside a shape, which is one line.
const LABEL_CHARS: usize = 120;

/// How a shape points at its element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeKind {
    Circle,
    Box,
    Arrow,
    /// A thick line under it, as a marker pen leaves one.
    Highlight,
    /// Its text alone, beside the element.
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

/// One shape at an element, with a text beside it where it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shape {
    pub kind: ShapeKind,
    pub element: u32,
    pub label: Option<String>,
    pub colour: Colour,
}

impl Shape {
    /// What follows the word of the line: the element, the text in quotes,
    /// which a note needs, and the colour.
    pub(super) fn read(kind: ShapeKind, args: &mut Args) -> Result<Self, Error> {
        let element = args.element()?;
        let label = match kind {
            ShapeKind::Note => Some(args.filled("the text of the note")?),
            ShapeKind::Circle | ShapeKind::Box | ShapeKind::Arrow | ShapeKind::Highlight => {
                args.optional_text()?
            }
        };
        if label
            .as_ref()
            .is_some_and(|label| label.chars().count() > LABEL_CHARS)
        {
            let why = format!("the text of a shape holds at most {LABEL_CHARS} characters");
            return Err(super::parse::invalid(why));
        }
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
            element,
            label,
            colour,
        })
    }

    /// The line, with its element as `called`.
    pub(super) fn line(&self, f: &mut fmt::Formatter<'_>, called: &str) -> fmt::Result {
        write!(f, "{} {called}", self.kind.word())?;
        if let Some(label) = &self.label {
            write!(f, " {}", quote(label))?;
        }
        if self.colour != Colour::default() {
            write!(f, " {}", self.colour.word())?;
        }
        Ok(())
    }
}
