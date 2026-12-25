//! Reads a model's reply: which of its lines are meant to run, and that
//! each of them is a line the command grammar takes.
//!
//! A reply is command lines, one per line, or one line that ends the
//! task: `done "what was done"` or `fail "why it cannot be done"`. Beside
//! command lines it may hold `note "what to remember"` lines: text the
//! model writes for its own later turns (see `noted`), which is never run.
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
//! said of a window the model was shown after its last lines ran. A `note`
//! stands beside a command line at the least: a reply of notes alone runs
//! nothing and keeps none, as any reply that holds no command line. Each
//! of the three takes its words in quotes, and words that show nothing are
//! not taken: a line that opens with `done` or `fail` and is written
//! otherwise runs nothing, and the model is told the form. So does such a
//! `note` line among the lines that are meant; before them it is talk.
//!
//! Talk is never run and never read for a meaning. Nothing here knows a
//! word but `done`, `fail` and `note`: a line runs when `parse_line` takes
//! it, and for no other reason, and the words of a note are read for none.

use crate::actions::{Command, Token, lex, parse_line};
use crate::text::{is_invisible, is_unprintable, printable, shorten};

/// The most characters of a line the model wrote that are told back to it.
const ECHO_CHARS: usize = 80;

/// What a reply asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Reply {
    /// Lines to run, in order: one at least. Then what the `note` lines
    /// beside them hold, in order, which is text for the model alone.
    Lines(Vec<Command>, Vec<String>),
    /// The model says the task is done, and what was done.
    Done(String),
    /// The model says the task cannot be done, and why.
    Fail(String),
}

/// One line that is meant.
pub(super) enum Line {
    Command(Command),
    /// `done` or `fail`.
    End(Reply),
    /// `note`, and its words.
    Note(String),
}

/// A word of the loop's own, which a line opens with: one of the two that
/// end a task, or `note`.
#[derive(Debug, Clone, Copy)]
enum OwnWord {
    Done,
    Fail,
    Note,
}

impl OwnWord {
    /// The word `text` opens with, when it is one of the three.
    fn of(text: &str) -> Option<Self> {
        let word = text
            .trim_start()
            .split(|c: char| c.is_whitespace() || c == '"')
            .next();
        match word {
            Some("done") => Some(Self::Done),
            Some("fail") => Some(Self::Fail),
            Some("note") => Some(Self::Note),
            _ => None,
        }
    }

    /// Whether the word ends a task. A line that opens with such a word is
    /// always meant; one that opens with `note` only when it is written in
    /// its form, so a sentence that starts with the word stays talk.
    const fn ends(self) -> bool {
        match self {
            Self::Done | Self::Fail => true,
            Self::Note => false,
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
            Self::Note => {
                "`note` is written `note \"what to remember\"`: the word, then your words in \
                 quotes, not empty, and nothing after it"
            }
        }
    }

    /// The line of this word with `words` in its quotes.
    fn line(self, words: String) -> Line {
        match self {
            Self::Done => Line::End(Reply::Done(words)),
            Self::Fail => Line::End(Reply::Fail(words)),
            Self::Note => Line::Note(words),
        }
    }
}

/// True for words that show nothing: empty, or only spaces and characters
/// that take no room.
fn blank(words: &str) -> bool {
    words
        .chars()
        .all(|c| c.is_whitespace() || is_invisible(c) || is_unprintable(c))
}

/// One line that is meant, or why it is not taken, in words for the model.
pub(super) fn line(text: &str) -> Result<Line, String> {
    let echo = || shorten(&printable(text.trim()), ECHO_CHARS);
    if let Some(word) = OwnWord::of(text) {
        if let Ok(tokens) = lex(text)
            && let [Token::Word(_), Token::Quoted(words)] = tokens.as_slice()
            && !blank(words)
        {
            return Ok(word.line(words.clone()));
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

/// Why a reply of `note` lines alone runs nothing and keeps none.
pub(super) const NOTE_ALONE: &str = "it holds a `note` and no command line: a note is kept only \
     beside the command lines of its reply, so this one was not kept";

/// Why a reply with more than one fenced block runs nothing.
pub(super) const BLOCKS: &str =
    "it holds more than one fenced block: put every line in one block, or use no fence";

/// Why a reply with lines and a `done` or a `fail` runs nothing.
pub(super) const NOT_ALONE: &str = "`done` and `fail` stand alone in a reply: send the lines \
     first, and say `done` when the window shows what they did";

/// Why a reply of more than `most` lines runs nothing.
pub(super) fn too_many(most: usize) -> String {
    format!("it holds more than {most} lines")
}

/// Whether `text` opens or closes a code fence: it starts with the mark,
/// with or without a word after it. A mark anywhere else in it breaks the
/// format.
pub(super) fn is_fence(text: &str) -> Result<bool, String> {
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
            !meant.is_empty() || line(text).is_ok() || OwnWord::of(text).is_some_and(OwnWord::ends)
        };
        if counts && !text.trim().is_empty() {
            meant.push(text);
        }
    }
    if meant.is_empty() {
        return Err("it holds no command line".to_owned());
    }
    if meant.len() > most {
        return Err(too_many(most));
    }
    let (mut commands, mut notes) = (Vec::new(), Vec::new());
    let mut end = None;
    for text in &meant {
        match line(text)? {
            Line::Command(command) => commands.push(command),
            Line::End(reply) => end = Some(reply),
            Line::Note(words) => notes.push(words),
        }
    }
    match (end, meant.len()) {
        (Some(end), 1) => Ok(end),
        (Some(_), _) => Err(NOT_ALONE.to_owned()),
        (None, _) if commands.is_empty() => Err(NOTE_ALONE.to_owned()),
        (None, _) => Ok(Reply::Lines(commands, notes)),
    }
}
