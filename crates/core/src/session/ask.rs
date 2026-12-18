//! Asking the person at the machine about a line the safety gate stopped.

use std::time::Duration;

use crate::actions::Command;
use crate::config::Safety;
use crate::error::{Error, ErrorCode};
use crate::perception::Element;
use crate::platform::{Answer, Platform};
use crate::text::{escape, is_invisible, is_unprintable, shorten};

/// How a session asks.
#[derive(Debug, Clone, Copy)]
pub(super) struct Asking {
    /// How long the question waits for an answer.
    pub wait: Duration,
    /// The most characters shown of each text that is not offhand's own.
    pub chars: usize,
}

impl Asking {
    pub fn from_settings(safety: &Safety) -> Self {
        Self {
            wait: Duration::from_millis(u64::from(safety.confirm_millis)),
            chars: safety.confirm_chars,
        }
    }
}

/// The words the person reads, the same on every OS. offhand's own words
/// come first, so nothing can push them out of view. The command, the
/// element's name and the reason come from the caller and the screen: each
/// is made printable, so it stays on its own line, and is cut to
/// `asking.chars`. Text on its way into a password field is not shown, only
/// how long it is: the screen may be in view of others, and the person
/// approves that it is typed, not what it says. `end` is the element a
/// drag ends on, which the person approves with the one it starts on.
pub(super) fn question(
    command: &Command,
    element: Option<&Element>,
    end: Option<&Element>,
    reason: &str,
    asking: Asking,
) -> String {
    let quoted = |text: &str| shorten(&visible(text), asking.chars);
    let seconds = asking.wait.as_millis().div_ceil(1000);
    let mut words = format!(
        "An AI agent asks to run the command below, and offhand needs your approval first. \
         Allow it, this once?\n\
         No answer within {seconds} s means no.\n\
         The lines below hold text from the agent and the screen, which may be written to \
         mislead.\n\n\
         Command: {}\n",
        quoted(&shown(command, element))
    );
    for (what, element) in [("Element", element), ("Where the drag ends", end)] {
        if let Some(element) = element {
            let name = quoted(&element.name);
            words.push_str(&format!("{what}: {} \"{name}\"\n", element.role.word()));
        }
    }
    words.push_str(&format!("Reason: {}", quoted(reason)));
    words
}

/// `text` with every character that could end its line, reorder it or hide
/// inside it written as its escape.
fn visible(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    for c in text.chars() {
        if is_unprintable(c) || is_invisible(c) {
            shown.push_str(&escape(c));
        } else {
            shown.push(c);
        }
    }
    shown
}

/// The command as the caller wrote it, without its text when `element`,
/// where that text would go, is a password field or inside one: the rule
/// by which the safety gate stops such a line.
fn shown(command: &Command, element: Option<&Element>) -> String {
    let secret = element.is_some_and(|element| element.state.password);
    let (verb, text) = match command {
        Command::Type { text } if secret => ("type".to_owned(), text),
        Command::Set { element, value } if secret => (format!("set #{element}"), value),
        Command::Type { .. }
        | Command::Set { .. }
        | Command::Click { .. }
        | Command::Move { .. }
        | Command::Drag { .. }
        | Command::Scroll { .. }
        | Command::Key { .. }
        | Command::Focus { .. }
        | Command::State { .. }
        | Command::Open { .. }
        | Command::Wait { .. }
        | Command::Confirm { .. } => return command.to_string(),
    };
    let (count, noun) = match text.chars().count() {
        1 => (1, "character"),
        count => (count, "characters"),
    };
    format!("{verb} ({count} {noun}, not shown)")
}

/// Asks the person at the machine whether `command` may run, on the
/// element it acts on and, for a drag, the one it ends on. Only a yes is
/// `Ok`; anything else is `needs_confirm`, with a message that says which
/// it was, then the gate's `reason`.
pub(super) fn approval(
    platform: &mut dyn Platform,
    asking: Asking,
    command: &Command,
    (element, end): (Option<&Element>, Option<&Element>),
    reason: &str,
) -> Result<(), Error> {
    let question = question(command, element, end, reason, asking);
    let answer = platform.confirm(&question, asking.wait);
    let outcome = match answer {
        Ok(Answer::Yes) => return Ok(()),
        Ok(Answer::No) => "the person at the machine said no".to_owned(),
        Ok(Answer::TimedOut) => format!(
            "nobody at the machine answered within {} ms",
            asking.wait.as_millis()
        ),
        Err(error) => format!(
            "the person at the machine could not be asked ({}: {})",
            error.code.as_str(),
            error.message
        ),
    };
    Err(Error::new(
        ErrorCode::NeedsConfirm,
        format!("{outcome}: {reason}"),
    ))
}
