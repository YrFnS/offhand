//! The canonical text of a command, as dry-run prints it.

use std::fmt;

use super::command::{Button, Command, Direction, Target, WindowChange};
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
        match self {
            Self::Click {
                target,
                button,
                double,
                modifiers,
            } => {
                write!(f, "click {target}")?;
                if *double {
                    f.write_str(" double")?;
                }
                match button {
                    Button::Left => {}
                    Button::Right => f.write_str(" right")?,
                    Button::Middle => f.write_str(" middle")?,
                }
                if !modifiers.is_empty() {
                    write!(f, " {modifiers}")?;
                }
                Ok(())
            }
            Self::Move { target } => write!(f, "move {target}"),
            Self::Drag { from, to } => write!(f, "drag {from} {to}"),
            Self::Scroll {
                target,
                direction,
                amount,
            } => {
                f.write_str("scroll")?;
                if let Some(target) = target {
                    write!(f, " {target}")?;
                }
                write!(f, " {direction}")?;
                if let Some(amount) = amount {
                    write!(f, " {amount}")?;
                }
                Ok(())
            }
            Self::Type { text } => write!(f, "type {}", quote(text)),
            Self::Set { element, value } => write!(f, "set #{element} {}", quote(value)),
            Self::Key { presses } => {
                f.write_str("key")?;
                for press in presses {
                    write!(f, " {press}")?;
                }
                Ok(())
            }
            Self::Focus { element } => write!(f, "focus #{element}"),
            Self::State { verb, element } => write!(f, "{} #{element}", verb.word()),
            Self::Window { change } => write!(f, "window {change}"),
            Self::Open { what } => write!(f, "open {}", quote(what)),
            Self::Wait { millis } => write!(f, "wait {millis}"),
            Self::Confirm { question } => write!(f, "confirm {}", quote(question)),
        }
    }
}

/// `text` as a quoted string the lexer reads back unchanged.
fn quote(text: &str) -> String {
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
