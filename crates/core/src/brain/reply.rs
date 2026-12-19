//! Reads a model's reply: which of its lines are meant to run, and that
//! each of them is a line the command grammar takes.
//!
//! A reply is command lines, one per line, or one line that ends the
//! task: `done "what was done"` or `fail "why it cannot be done"`.
//!
//! Which lines are meant is decided by the reply's shape alone:
//!
//! - A reply with a code fence means the lines inside it, and what is
//!   outside it is the model's talk. A fence is a line that starts with
//!   three backticks, with or without a word after them, and holds no
//!   other three. A reply holds one fenced block at most: more than one,
//!   a fence that is opened and not closed, or three backticks anywhere
//!   but at the start of a line, and none of the reply runs. Each says
//!   which rule it broke.
//! - A reply with none means its lines from the first one the grammar
//!   takes: what is before that is the model's talk.
//!
//! Every line that is meant must be one the grammar takes, or the reply
//! runs nothing: a model that wrote one line wrong may have meant the
//! others to follow it. `done` and `fail` stand alone, so that `done` is
//! said of a window the model was shown after its last lines ran. Each
//! takes its reason in quotes, and a reason that shows nothing is not
//! taken: a line that opens with either word and is written otherwise
//! runs nothing, and the model is told the form.
//!
//! Talk is never run and never read for a meaning. Nothing here knows a
//! word but `done` and `fail`: a line runs when `parse_line` takes it, and
//! for no other reason.

use crate::actions::{Command, Token, lex, parse_line};
use crate::text::{is_invisible, is_unprintable, printable, shorten};

/// The most characters of a line the model wrote that are told back to it.
const ECHO_CHARS: usize = 80;

/// What a reply asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Reply {
    /// Lines to run, in order: one at least.
    Lines(Vec<Command>),
    /// The model says the task is done, and what was done.
    Done(String),
    /// The model says the task cannot be done, and why.
    Fail(String),
}

/// One line that is meant.
enum Line {
    Command(Command),
    /// `done` or `fail`.
    End(Reply),
}

/// The word that ends a task, which a line opens with.
#[derive(Debug, Clone, Copy)]
enum EndWord {
    Done,
    Fail,
}

impl EndWord {
    /// The word `text` opens with, when it is `done` or `fail`.
    fn of(text: &str) -> Option<Self> {
        let word = text
            .trim_start()
            .split(|c: char| c.is_whitespace() || c == '"')
            .next();
        match word {
            Some("done") => Some(Self::Done),
            Some("fail") => Some(Self::Fail),
            _ => None,
        }
    }

    /// How a line with this word is written.
    const fn form(self) -> &'static str {
        match self {
            Self::Done => {
                "`done` is written `done \"what was done\"`: the word, then what was done in \
                 quotes, not empty, and nothing after it"
            }
            Self::Fail => {
                "`fail` is written `fail \"why\"`: the word, then why in quotes, not empty, \
                 and nothing after it"
            }
        }
    }

    fn reply(self, reason: String) -> Reply {
        match self {
            Self::Done => Reply::Done(reason),
            Self::Fail => Reply::Fail(reason),
        }
    }
}

/// True for a reason that shows nothing: empty, or only spaces and
/// characters that take no room.
fn blank(reason: &str) -> bool {
    reason
        .chars()
        .all(|c| c.is_whitespace() || is_invisible(c) || is_unprintable(c))
}

/// One line that is meant, or why it is not taken, in words for the model.
fn line(text: &str) -> Result<Line, String> {
    let echo = || shorten(&printable(text.trim()), ECHO_CHARS);
    if let Some(word) = EndWord::of(text) {
        if let Ok(tokens) = lex(text)
            && let [Token::Word(_), Token::Quoted(reason)] = tokens.as_slice()
            && !blank(reason)
        {
            return Ok(Line::End(word.reply(reason.clone())));
        }
        return Err(format!("`{}` is not taken: {}", echo(), word.form()));
    }
    parse_line(text)
        .map(Line::Command)
        .map_err(|error| format!("`{}` is no command line: {}", echo(), error.message))
}

/// The mark that opens and closes a code fence.
const FENCE: &str = "```";

/// Why a reply with a fence mark that opens no fence runs nothing.
pub(super) const MARK_INSIDE: &str = "it holds ``` somewhere other than at the start of a line: \
     a fence is a line that starts with ``` and holds no other ```";

/// Why a reply with a fence that is not closed runs nothing.
pub(super) const UNCLOSED: &str = "it opens a code fence and never closes it";

/// Why a reply with more than one fenced block runs nothing.
pub(super) const BLOCKS: &str =
    "it holds more than one fenced block: put every line in one block, or use no fence";

/// Whether `text` opens or closes a code fence: it starts with the mark,
/// with or without a word after it. A mark anywhere else in it breaks the
/// format.
fn is_fence(text: &str) -> Result<bool, String> {
    match text.find(FENCE) {
        None => Ok(false),
        Some(0) if !text.trim_start_matches('`').contains(FENCE) => Ok(true),
        Some(_) => Err(MARK_INSIDE.to_owned()),
    }
}

/// What `reply` asks for, or why none of it runs, in words for the model.
/// More than `most` lines is too many, as for a batch of `offhand mcp`.
pub(super) fn parse(reply: &str, most: usize) -> Result<Reply, String> {
    let mut fences = 0;
    for text in reply.lines() {
        fences += usize::from(is_fence(text)?);
    }
    if fences % 2 == 1 {
        return Err(UNCLOSED.to_owned());
    }
    if fences > 2 {
        return Err(BLOCKS.to_owned());
    }
    let fenced = fences == 2;
    let mut inside = false;
    let mut meant = Vec::new();
    for text in reply.lines() {
        if is_fence(text)? {
            inside = !inside;
            continue;
        }
        let counts = if fenced {
            inside
        } else {
            !meant.is_empty() || line(text).is_ok() || EndWord::of(text).is_some()
        };
        if counts && !text.trim().is_empty() {
            meant.push(text);
        }
    }
    if meant.is_empty() {
        return Err("it holds no command line".to_owned());
    }
    if meant.len() > most {
        return Err(format!("it holds more than {most} lines"));
    }
    let mut commands = Vec::new();
    let mut end = None;
    for text in &meant {
        match line(text)? {
            Line::Command(command) => commands.push(command),
            Line::End(reply) => end = Some(reply),
        }
    }
    match (end, meant.len()) {
        (Some(end), 1) => Ok(end),
        (Some(_), _) => Err(
            "`done` and `fail` stand alone in a reply: send the lines first, and say `done` \
             when the window shows what they did"
                .to_owned(),
        ),
        (None, _) => Ok(Reply::Lines(commands)),
    }
}
