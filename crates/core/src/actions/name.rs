//! A line that names its element by what a snapshot prints of it, and not
//! by its number: `click button "Select"`.
//!
//! Such a line is a command of its own, so that no code can take it for one
//! whose element is known. The session finds the element when the line runs
//! (`session::names`) and goes on with the same line under a number.

use std::fmt;

use super::command::{Command, Target};
use super::display;
use super::hold::Hold;
use crate::perception::Role;

/// What a line calls an element: `button "Select"`, or `"Select"` alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name {
    pub role: Option<Role>,
    /// Never empty.
    pub text: String,
}

/// The elements a line may hold: the one it acts on, and where a drag ends.
pub(super) type Names = [Option<Name>; 2];

/// A line with a name in the place of at least one number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedLine {
    /// The line, with the number 0, which no element has, where a name is.
    line: Box<Command>,
    names: Names,
}

impl Command {
    /// `self`, with `names` in the places of its elements, in its order. It
    /// is `self` when there is none.
    pub(super) fn with_names(self, names: Names) -> Self {
        if names.iter().all(Option::is_none) {
            return self;
        }
        Self::Named(NamedLine {
            line: Box::new(self),
            names,
        })
    }

    /// The number of each element the line may hold, in its order.
    fn elements(&mut self) -> [Option<&mut u32>; 2] {
        const fn of(target: &mut Target) -> Option<&mut u32> {
            match target {
                Target::Element(id) => Some(id),
                Target::Point { .. } => None,
            }
        }
        match self {
            Self::Click { target, .. }
            | Self::Move { target, .. }
            | Self::Hold {
                what: Hold::Mouse { target, .. },
            } => [of(target), None],
            Self::Drag { from, to } => [of(from), of(to)],
            Self::Scroll { target, .. } => [target.as_mut().and_then(of), None],
            Self::Set { element, .. } | Self::Focus { element } | Self::State { element, .. } => {
                [Some(element), None]
            }
            Self::Shape(shape) => [Some(&mut shape.element), None],
            Self::Named(_)
            | Self::Clear
            | Self::Type { .. }
            | Self::Hold {
                what: Hold::Keys(_) | Hold::Key(_),
            }
            | Self::Release { .. }
            | Self::Key { .. }
            | Self::Window { .. }
            | Self::Open { .. }
            | Self::Wait { .. }
            | Self::WaitFor { .. }
            | Self::Close { .. }
            | Self::Upload { .. }
            | Self::Clipboard { .. }
            | Self::Confirm { .. } => [None, None],
        }
    }
}

impl NamedLine {
    /// The line without its names: what it does, and to an element with the
    /// number 0, which no snapshot has, where it names one.
    pub fn line(&self) -> &Command {
        &self.line
    }

    /// The same names in `line`, which has its elements in the same order.
    pub(crate) fn with(&self, line: Command) -> Command {
        line.with_names(self.names.clone())
    }

    /// The name of the element the line acts on, and of the one a drag ends
    /// on, where it gives one.
    pub const fn names(&self) -> &[Option<Name>; 2] {
        &self.names
    }

    /// The elements the line gives by number all the same: a drag can start
    /// at one and end at a name.
    pub fn numbers(&self) -> Vec<u32> {
        let mut line = Command::clone(&self.line);
        let elements = line.elements().into_iter().zip(&self.names);
        elements
            .filter(|(_, name)| name.is_none())
            .filter_map(|(id, _)| id.copied())
            .collect()
    }

    /// The line with a number in the place of each name, which `find`
    /// gives, told whether it is the one a drag ends on. The first that
    /// finds none ends it.
    pub fn numbered<E>(
        &self,
        mut find: impl FnMut(&Name, bool) -> Result<u32, E>,
    ) -> Result<Command, E> {
        let mut line = Command::clone(&self.line);
        let names = self.names.iter().zip([false, true]);
        for (element, (name, ends)) in line.elements().into_iter().zip(names) {
            if let (Some(element), Some(name)) = (element, name) {
                *element = find(name, ends)?;
            }
        }
        Ok(line)
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(role) = self.role {
            write!(f, "{} ", role.word())?;
        }
        f.write_str(&display::quote(&self.text))
    }
}

impl fmt::Display for NamedLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        display::line(f, &self.line, &self.names)
    }
}
