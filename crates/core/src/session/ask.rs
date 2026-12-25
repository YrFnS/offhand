//! Asking the person at the machine about a line the safety gate stopped.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use super::lasting::{self, Said};
use crate::actions::{Command, Hold, Key, KeyCombo};
use crate::config::Safety;
use crate::error::{Error, ErrorCode};
use crate::perception::Element;
use crate::platform::{Answer, Platform};
use crate::safety::{secret_field, types_character};
use crate::text::{printable, quote, quote_shown, shorten, visible};

/// How a session asks.
#[derive(Debug, Clone)]
pub(super) struct Asking {
    /// How long the question waits for an answer.
    pub wait: Duration,
    /// The most characters shown of each text that is not offhand's own.
    pub chars: usize,
    /// The most questions the session puts to the person (see
    /// `Session::with_questions`), and how many it has put, which every copy
    /// of this counts together.
    pub most: usize,
    put: Rc<Cell<usize>>,
    /// How long a yes to a button that sends may last (see `lasting`), and
    /// what was said of each, which every copy of this shares.
    pub lasting: Duration,
    pub said: Rc<RefCell<Vec<Said>>>,
}

impl Asking {
    pub fn from_settings(safety: &Safety) -> Self {
        Self {
            wait: Duration::from_millis(u64::from(safety.confirm_millis)),
            chars: safety.confirm_chars,
            most: usize::MAX,
            put: Rc::default(),
            lasting: lasting::minutes(safety.send_minutes),
            said: Rc::default(),
        }
    }

    /// Puts `question` to the person and gives their answer. Once the
    /// session has put as many as it may, nobody is asked, which is no yes.
    pub fn put(&self, platform: &mut dyn Platform, question: &str) -> Result<Answer, Error> {
        if self.put.get() >= self.most {
            let most = self.most;
            return Err(Error::new(
                ErrorCode::NeedsConfirm,
                format!("this run may put {most} questions to them, and has"),
            ));
        }
        self.put.set(self.put.get() + 1);
        platform.confirm(question, self.wait)
    }
}

/// The words the person reads, the same on every OS. offhand's own words
/// come first, so nothing can push them out of view. The command, the
/// element's name and the reason come from the caller and the screen: each
/// is made printable, so it stays on its own line, and is cut to
/// `asking.chars`. A name, or a text of the caller's, stands in quotation
/// marks that nothing in it can end: a window that draws text from right to
/// left orders it by them (`dialog_order` in the Linux crate). Text on its way into a password field, or a field for the
/// details of a payment card, is not shown, only how long it is: the screen
/// may be in view of others, and the person approves that it is typed or
/// set, not what it says. `end` is the element a drag ends on, which the person
/// approves with the one it starts on.
pub(super) fn question(
    command: &Command,
    element: Option<&Element>,
    end: Option<&Element>,
    reason: &str,
    asking: &Asking,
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
            let name = quote_shown(&element.name, asking.chars);
            words.push_str(&format!("{what}: {} {name}\n", element.role.word()));
        }
    }
    words.push_str(&format!("Reason: {}", quoted(&why(command, reason))));
    words
}

/// The gate's `reason`, with the text of the caller's that it repeats as it
/// is, or in backticks, in quotation marks as every name is.
fn why(command: &Command, reason: &str) -> String {
    match command {
        Command::Confirm { question } => quote(question, usize::MAX),
        Command::Open { what } => {
            let bare = format!("`{}`", printable(what));
            reason.replacen(&bare, &quote(what, usize::MAX), 1)
        }
        Command::Click { .. }
        | Command::Move { .. }
        | Command::Hold { .. }
        | Command::Release { .. }
        | Command::Drag { .. }
        | Command::Scroll { .. }
        | Command::Type { .. }
        | Command::Set { .. }
        | Command::Key { .. }
        | Command::Focus { .. }
        | Command::State { .. }
        | Command::Window { .. }
        | Command::Close { .. }
        | Command::Upload { .. }
        | Command::Clipboard { .. }
        | Command::Shape(_)
        | Command::Clear
        | Command::Wait { .. }
        | Command::WaitFor { .. }
        | Command::Named(_) => reason.to_owned(),
    }
}

/// The command as the caller wrote it, without its text when `element`,
/// where that text would go, is one `safety::secret_field` names: the
/// rule by which the safety gate stops such a line.
fn shown(command: &Command, element: Option<&Element>) -> String {
    let secret = element.is_some_and(|element| secret_field(element).is_some());
    let (verb, count) = match command {
        Command::Named(named) => return shown(named.line(), element),
        Command::Type { text } if secret => ("type".to_owned(), text.chars().count()),
        Command::Set { element, value } if secret => {
            (format!("set #{element}"), value.chars().count())
        }
        // The keys of a character are the text a `type` line would hide.
        Command::Key { presses } if secret && presses.iter().any(types_character) => {
            let chars = presses.iter().filter(|press| types_character(press));
            ("key".to_owned(), chars.map(|p| usize::from(p.repeat)).sum())
        }
        Command::Hold {
            what: Hold::Key(KeyCombo {
                key: Key::Char(_), ..
            }),
        } if secret => ("hold".to_owned(), 1),
        Command::Type { .. }
        | Command::Set { .. }
        | Command::Click { .. }
        | Command::Move { .. }
        | Command::Hold { .. }
        | Command::Release { .. }
        | Command::Drag { .. }
        | Command::Scroll { .. }
        | Command::Key { .. }
        | Command::Focus { .. }
        | Command::State { .. }
        | Command::Window { .. }
        | Command::Open { .. }
        | Command::Close { .. }
        | Command::Upload { .. }
        | Command::Clipboard { .. }
        | Command::Shape(_)
        | Command::Clear
        | Command::Wait { .. }
        | Command::WaitFor { .. }
        | Command::Confirm { .. } => return command.to_string(),
    };
    let noun = if count == 1 {
        "character"
    } else {
        "characters"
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
    let question = question(command, element, end, reason, &asking);
    let answer = asking.put(platform, &question);
    let outcome = match answer {
        Ok(Answer::Yes) => return Ok(()),
        Ok(Answer::No) => "The person at the machine said no.".to_owned(),
        Ok(Answer::TimedOut) => format!(
            "Nobody at the machine answered within {} ms.",
            asking.wait.as_millis()
        ),
        Err(error) => format!(
            "This line needs the yes of the person at the machine, and they could not be \
             asked: {}.",
            error.message
        ),
    };
    Err(Error::new(
        ErrorCode::NeedsConfirm,
        format!("{outcome} The line was stopped for: {reason}. {WHAT_TO_DO}"),
    ))
}

/// What a caller does after a question a person was to answer, and after a
/// setting of theirs that says no; the same words for every cause and OS.
pub(super) const WHAT_TO_DO: &str =
    "Tell the person, and do not try to reach the same end another way.";

/// Asks the person once whether an auto session may use their mouse and
/// keyboard until it ends (`drive.allow = "ask"`). The words are offhand's
/// own: nothing in them is the caller's or the screen's. A yes is to that
/// and to no line of the session, and `approval` never counts for it. The
/// error says why it is no yes.
pub(super) fn real_input(platform: &mut dyn Platform, asking: &Asking) -> Result<(), String> {
    let seconds = asking.wait.as_millis().div_ceil(1000);
    let question = format!(
        "An AI agent asks to use your own mouse and keyboard, and offhand needs your approval \
         first. Allow it, until this session of the agent ends?\n\
         No answer within {seconds} s means no.\n\n\
         A step of its work cannot be done behind your windows. With a yes, offhand moves your \
         pointer, types, and opens or brings forward windows for the steps that need it.\n\
         Your own mouse or keyboard pauses that. A step that sends, deletes, pays or signs in \
         still asks you."
    );
    match asking.put(platform, &question) {
        Ok(Answer::Yes) => Ok(()),
        Ok(Answer::No) => Err("the person at the machine said no to it".to_owned()),
        Ok(Answer::TimedOut) => Err(format!(
            "nobody at the machine answered whether it may, within {} ms",
            asking.wait.as_millis()
        )),
        Err(error) => Err(format!(
            "the person at the machine could not be asked whether it may: {}",
            error.message
        )),
    }
}
