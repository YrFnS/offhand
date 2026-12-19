//! Reads a model's reply: which of its lines are meant to run, and that
//! each of them is a line the command grammar takes.
//!
//! A reply is command lines, one per line, or one line that ends the
//! task: `done "what was done"` or `fail "why it cannot be done"`.
//!
//! Which lines are meant is decided by the reply's shape alone:
//!
//! - A reply with a code fence means the lines inside its fences, and
//!   what is outside them is the model's talk.
//! - A reply with none means its lines from the first one the grammar
//!   takes: what is before that is the model's talk.
//!
//! Every line that is meant must be one the grammar takes, or the reply
//! runs nothing: a model that wrote one line wrong may have meant the
//! others to follow it. `done` and `fail` stand alone, so that `done` is
//! said of a window the model was shown after its last lines ran.
//!
//! Talk is never run and never read for a meaning. Nothing here knows a
//! word but `done` and `fail`: a line runs when `parse_line` takes it, and
//! for no other reason.

use crate::actions::{Command, Token, lex, parse_line};
use crate::error::Error;
use crate::text::{printable, shorten};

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

fn line(text: &str) -> Result<Line, Error> {
    if let Ok(tokens) = lex(text)
        && let [Token::Word(word), Token::Quoted(reason)] = tokens.as_slice()
    {
        match word.as_str() {
            "done" => return Ok(Line::End(Reply::Done(reason.clone()))),
            "fail" => return Ok(Line::End(Reply::Fail(reason.clone()))),
            _ => {}
        }
    }
    parse_line(text).map(Line::Command)
}

/// The line that opens or closes a code fence, with or without a word
/// after the marks.
fn is_fence(text: &str) -> bool {
    text.trim_start().starts_with("```")
}

/// What `reply` asks for, or why none of it runs, in words for the model.
/// More than `most` lines is too many, as for a batch of `offhand mcp`.
pub(super) fn parse(reply: &str, most: usize) -> Result<Reply, String> {
    let fenced = reply.lines().any(is_fence);
    let mut inside = false;
    let mut meant = Vec::new();
    for text in reply.lines() {
        if is_fence(text) {
            inside = !inside;
            continue;
        }
        let counts = if fenced {
            inside
        } else {
            !meant.is_empty() || line(text).is_ok()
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
        let read = line(text).map_err(|error| {
            let echo = shorten(&printable(text.trim()), ECHO_CHARS);
            format!("`{echo}` is no command line: {}", error.message)
        })?;
        match read {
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
