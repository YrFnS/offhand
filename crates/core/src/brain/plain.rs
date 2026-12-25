//! The plain commands: tasks that say one step and nothing else, which the
//! loop runs with no model.
//!
//! ```text
//! scroll down            also up, left, right: what scrolls most of the window
//! open Notepad           also launch: an app by its whole name of three words
//!                        at the most, or of any words in quotes, or an address
//! press ctrl+s           a key or a combination, as `key` takes it
//! click Save             the one element of the window with this name
//! minimize the window    also maximize, restore
//! ```
//!
//! The list is fixed, and a task is on it as a whole or not at all: one with
//! more to it is the model's to read. Such a task becomes a command line, the
//! first reply of the run, and goes the way of every reply: through the
//! session and its safety gate. When the line ran, the task is over. When it
//! did not, the model goes on from there as after a reply of its own.

use crate::actions::parse_line;
use crate::perception::{Bounds, Element, Snapshot};
use crate::text::{fold, unmarked};

/// The words that join a step to more: with one of them the rest of a task
/// is no name.
const MORE: [&str; 3] = ["and", "then", "until"];

/// The words a thing begins with that a person speaks of and that is no app.
const SPOKEN_OF: [&str; 6] = ["the", "a", "an", "my", "this", "that"];

/// The most words of an app's name that stands without quotes. A longer one
/// is as a rule something in the window: "open the last message of Sam".
const APP_WORDS: usize = 3;

/// A task that is one plain command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Plain {
    /// A line that names all it needs.
    Line(String),
    /// The line that opens an app or an address, and its name.
    Open(String, String),
    /// A scroll in this direction, of an element that is still to be found.
    Scroll(String),
    /// A click on the element so named.
    Click(String),
}

/// Whether `task` is a plain command, which needs no model.
pub fn is_plain(task: &str) -> bool {
    Plain::of(task).is_some()
}

/// `text` in the quotes of a command line.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\"))
}

/// The name that ends a task, with or without quotes. None when it says more
/// than a name.
fn name(rest: &str) -> Option<&str> {
    let rest = rest.trim();
    let inner = rest.strip_prefix('"').and_then(|r| r.strip_suffix('"'));
    let name = inner.unwrap_or(rest);
    let more = |word: &str| MORE.iter().any(|more| word.eq_ignore_ascii_case(more));
    let joined = name.contains([',', ';', '\n']) || name.split_whitespace().any(more);
    let named = !name.trim().is_empty() && !name.contains('"');
    (named && (inner.is_some() || !joined)).then_some(name)
}

/// Whether `name`, which stood as `rest` in the task, may be what `open`
/// takes and not something in the window.
fn opens(rest: &str, name: &str) -> bool {
    let words: Vec<&str> = name.split_whitespace().collect();
    let spoken_of = |word: &&str| SPOKEN_OF.iter().any(|of| word.eq_ignore_ascii_case(of));
    rest != name
        || words.len() <= APP_WORDS
            && !words.first().is_some_and(spoken_of)
            && !name.contains(['\'', '\u{2019}'])
}

impl Plain {
    /// The plain command `task` is, if it is one.
    pub(super) fn of(task: &str) -> Option<Self> {
        let task = task.trim();
        let (verb, rest) = task.split_once(char::is_whitespace)?;
        let rest = rest.trim();
        let line = match verb.to_ascii_lowercase().as_str() {
            "scroll" => {
                let direction = rest.to_ascii_lowercase();
                let known = ["up", "down", "left", "right"].contains(&direction.as_str());
                return known.then_some(Self::Scroll(direction));
            }
            "click" => return name(rest).map(|name| Self::Click(name.to_owned())),
            "open" | "launch" => {
                let name = name(rest).filter(|name| opens(rest, name))?;
                let line = format!("open {}", quoted(name));
                let taken = parse_line(&line).is_ok();
                return taken.then(|| Self::Open(line, name.to_owned()));
            }
            "press" if !rest.contains(char::is_whitespace) => format!("key {rest}"),
            verb @ ("minimize" | "maximize" | "restore")
                if ["window", "the window"].contains(&rest.to_ascii_lowercase().as_str()) =>
            {
                format!("window {verb}")
            }
            _ => return None,
        };
        // What the grammar does not take is no plain command either: a key
        // that is not one, for example the name of a button.
        parse_line(&line).is_ok().then_some(Self::Line(line))
    }

    /// The command line for the window as `snapshot` read it. None when the
    /// window has not the one element the command is of, or has one to click
    /// that is called as the app to open: a model may see what is meant.
    pub(super) fn line(self, snapshot: Option<&Snapshot>) -> Option<String> {
        let elements = snapshot.map_or(&[][..], Snapshot::elements);
        let called = |name: &str| -> Vec<u32> {
            let wanted = fold(&unmarked(name));
            let named = |element: &&Element| {
                element.capabilities.press && fold(&unmarked(&element.name)) == wanted
            };
            let found = elements.iter().filter(named);
            found.map(|element| element.id).collect()
        };
        match self {
            Self::Line(line) => Some(line),
            Self::Scroll(direction) => {
                let scrolls = |element: &&Element| element.capabilities.scroll;
                let area = |element: &&Element| {
                    let size = |of: Bounds| u64::from(of.width) * u64::from(of.height);
                    (
                        element.bounds.map_or(0, size),
                        std::cmp::Reverse(element.id),
                    )
                };
                let most = elements.iter().filter(scrolls).max_by_key(area)?;
                Some(format!("scroll #{} {direction}", most.id))
            }
            Self::Open(line, name) => called(&name).is_empty().then_some(line),
            Self::Click(name) => match called(&name).as_slice() {
                [one] => Some(format!("click #{one}")),
                _ => None,
            },
        }
    }
}
