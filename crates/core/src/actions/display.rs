//! The canonical text of a command, as dry-run prints it.

use std::fmt;

use super::command::{Button, Clip, Command, Direction, Target, WindowChange};
use super::hold::Hold;
use super::name::{Name, Names};
use crate::text::{escape, is_unprintable};

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Element(id) => write!(f, "#{id}"),
            Self::Point { x, y } => write!(f, "{x},{y}"),
        }
    }
}

impl fmt::Display for Direction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Up => "up",
            Self::Down => "down",
            Self::Left => "left",
            Self::Right => "right",
        })
    }
}

impl fmt::Display for WindowChange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Front => f.write_str("front"),
            Self::Move { x, y } => write!(f, "move {x},{y}"),
            Self::Resize { width, height } => write!(f, "resize {width}x{height}"),
            Self::Minimize => f.write_str("minimize"),
            Self::Maximize => f.write_str("maximize"),
            Self::Restore => f.write_str("restore"),
        }
    }
}

impl fmt::Display for Command {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        line(f, self, &[None, None])
    }
}

/// `command`, with each of `names` in the place of the element it names.
pub(super) fn line(
    f: &mut fmt::Formatter<'_>,
    command: &Command,
    [name, end]: &Names,
) -> fmt::Result {
    let called = |target: Target, name: &Option<Name>| match name {
        Some(name) => name.to_string(),
        None => target.to_string(),
    };
    let element = |id: u32| called(Target::Element(id), name);
    match command {
        Command::Click {
            target,
            button,
            double,
            modifiers,
        } => {
            write!(f, "click {}", called(*target, name))?;
            if *double {
                f.write_str(" double")?;
            }
            f.write_str(pressed(*button))?;
            if !modifiers.is_empty() {
                write!(f, " {modifiers}")?;
            }
            Ok(())
        }
        Command::Move { target, .. } => write!(f, "move {}", called(*target, name)),
        Command::Drag { from, to } => {
            write!(f, "drag {} {}", called(*from, name), called(*to, end))
        }
        Command::Scroll {
            target,
            direction,
            amount,
        } => {
            f.write_str("scroll")?;
            if let Some(target) = target {
                write!(f, " {}", called(*target, name))?;
            }
            write!(f, " {direction}")?;
            if let Some(amount) = amount {
                write!(f, " {amount}")?;
            }
            Ok(())
        }
        Command::Type { text } => write!(f, "type {}", quote(text)),
        Command::Set { element: id, value } => {
            write!(f, "set {} {}", element(*id), quote(value))
        }
        Command::Key { presses } => {
            f.write_str("key")?;
            for press in presses {
                write!(f, " {press}")?;
            }
            Ok(())
        }
        Command::Hold { what } => match what {
            Hold::Keys(modifiers) => write!(f, "hold {modifiers}"),
            // The rest of the combination is what other lines hold.
            Hold::Key(combo) => write!(f, "hold {}", combo.key),
            Hold::Mouse { target, button } => {
                let on = called(*target, name);
                write!(f, "hold mouse {on}{}", pressed(*button))
            }
        },
        Command::Release { what } => write!(f, "{what}"),
        Command::Focus { element: id } => write!(f, "focus {}", element(*id)),
        Command::State { verb, element: id } => write!(f, "{} {}", verb.word(), element(*id)),
        Command::Window { change } => write!(f, "window {change}"),
        Command::Open { what } => write!(f, "open {}", quote(what)),
        Command::Upload { path } => write!(f, "upload {}", quote(path)),
        Command::Close { app } => write!(f, "close {}", quote(app)),
        Command::Clipboard { does } => match does {
            Clip::Get => f.write_str("clipboard get"),
            Clip::Set(text) => write!(f, "clipboard set {}", quote(text)),
            Clip::Clear => f.write_str("clipboard clear"),
        },
        Command::Shape(shape) => shape.line(f, &element(shape.element)),
        Command::Clear => f.write_str("clear"),
        Command::Wait { millis } => write!(f, "wait {millis}"),
        Command::WaitFor { text, gone, millis } => {
            write!(f, "wait {}", quote(text))?;
            if *gone {
                f.write_str(" gone")?;
            }
            millis.map_or(Ok(()), |millis| write!(f, " {millis}"))
        }
        Command::Named(named) => write!(f, "{named}"),
        Command::Confirm { question } => write!(f, "confirm {}", quote(question)),
    }
}

/// The button as a line ends with it, which says nothing of the left one.
const fn pressed(button: Button) -> &'static str {
    match button {
        Button::Left => "",
        Button::Right => " right",
        Button::Middle => " middle",
    }
}

/// `text` as a quoted string the lexer reads back unchanged.
pub(super) fn quote(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for c in text.chars() {
        match c {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            '\t' => quoted.push_str("\\t"),
            '\r' => quoted.push_str("\\r"),
            other if is_unprintable(other) => quoted.push_str(&escape(other)),
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
}
