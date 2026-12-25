//! The lines of the model's earlier replies, as each turn shows them.
//!
//! The model keeps nothing between turns, and the answer to its last reply
//! counts lines without naming them. With that alone it cannot know which
//! lines it has sent: asked to press a button whose press it could not
//! tell from the window, it pressed again each turn. So a turn lists the
//! lines of its last replies that went to the session, whether each ran,
//! and whether the window read otherwise after them.
//!
//! What is listed is bounded: the last `run.remembers` such replies, each
//! of `limits.batch_lines` lines at the most, each line and each element
//! cut to `LINE_CHARS`. A line is written as the grammar prints it and an
//! element as the look printed it, so each stays on its own line with what
//! came from the screen inside its quotes.

use std::collections::VecDeque;

use super::look::Look;
use crate::actions::{Command, Hold, Target};
use crate::modes::Mode;
use crate::text::{shorten, visible};

/// The most characters of one line of a reply, and of one element, that a
/// turn lists.
// Fixed: it only has to tell the model which line it sent, and what a longer
// one put into the window is in the window.
const LINE_CHARS: usize = 200;

/// The replies of one task whose lines went to the session, oldest first.
#[derive(Debug)]
pub(super) struct Past {
    replies: VecDeque<String>,
    /// The most a turn lists.
    most: usize,
}

impl Past {
    pub(super) const fn new(most: usize) -> Self {
        Self {
            replies: VecDeque::new(),
            most,
        }
    }

    /// Adds reply `number` of the task, counted from 1, whose lines are
    /// `sent` as `lines` wrote them. `changed` says whether the window
    /// read otherwise on the look after it than on the look before.
    pub(super) fn add(&mut self, number: usize, changed: bool, sent: &str) {
        let after = if changed { "otherwise" } else { "the same" };
        self.replies.push_back(format!(
            "reply {number}, after which the window read {after}:\n{sent}"
        ));
        if self.replies.len() > self.most {
            self.replies.pop_front();
        }
    }

    /// What a turn shows of them. Empty when there is none.
    pub(super) fn shown(&self) -> String {
        self.replies.iter().map(String::as_str).collect()
    }
}

/// The lines of one reply, one to a line: whether each ran, the line, and
/// for a line that names an element, that element as `screen` showed it,
/// which is the look the reply was written of. The first `ran` of them ran;
/// in a dry run they passed every check and nothing was done.
pub(super) fn lines(lines: &[Command], ran: usize, mode: Mode, screen: &Look) -> String {
    let mut text = String::new();
    for (at, line) in lines.iter().enumerate() {
        let became = match (at < ran, mode) {
            (true, Mode::Guide | Mode::Background | Mode::Auto | Mode::Drive) => "ran",
            (true, Mode::DryRun) => "passed, not done",
            (false, Mode::DryRun | Mode::Guide | Mode::Background | Mode::Auto | Mode::Drive) => {
                "not run"
            }
        };
        let line_text = visible(&shorten(&line.to_string(), LINE_CHARS));
        text.push_str(&format!("  {became}: {line_text}"));
        // After the line: nothing the model wrote follows text from the
        // screen, which a cut can leave with its quote open.
        for element in named(line).into_iter().flatten() {
            if let Some(was) = element_line(screen, element) {
                text.push_str(&format!(", which was: {}", shorten(was, LINE_CHARS)));
            }
        }
        text.push('\n');
    }
    text
}

/// The elements a line names by number: an element called by its name has
/// the number 0 here, which no look shows.
fn named(line: &Command) -> [Option<u32>; 2] {
    const fn element(target: Target) -> Option<u32> {
        match target {
            Target::Element(element) => Some(element),
            Target::Point { .. } => None,
        }
    }
    match *line {
        Command::Named(ref by_name) => named(by_name.line()),
        Command::Click { target, .. }
        | Command::Move { target, .. }
        | Command::Hold {
            what: Hold::Mouse { target, .. },
        } => [element(target), None],
        Command::Drag { from, to } => [element(from), element(to)],
        Command::Scroll { target, .. } => match target {
            Some(target) => [element(target), None],
            None => [None, None],
        },
        Command::Set { element, .. }
        | Command::Focus { element }
        | Command::State { element, .. } => [Some(element), None],
        Command::Hold { .. }
        | Command::Release { .. }
        | Command::Type { .. }
        | Command::Key { .. }
        | Command::Window { .. }
        | Command::Open { .. }
        | Command::Close { .. }
        | Command::Upload { .. }
        | Command::Clipboard { .. }
        | Command::Shape(_)
        | Command::Clear
        | Command::Wait { .. }
        | Command::WaitFor { .. }
        | Command::Confirm { .. } => [None, None],
    }
}

/// The line of element `element` in `screen`, without its indent. None when
/// the window was not read, or shows no such element.
fn element_line(screen: &Look, element: u32) -> Option<&str> {
    let Look::Read(text) = screen else {
        return None;
    };
    let number = format!("#{element} ");
    text.lines()
        .map(str::trim_start)
        .find(|line| line.starts_with(&number))
}
