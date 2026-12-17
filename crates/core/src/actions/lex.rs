//! Splits one command line into words and quoted strings.

use std::iter::Peekable;
use std::str::Chars;

use crate::error::{Error, ErrorCode};

/// One token of a command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    Word(String),
    Quoted(String),
}

/// Tokenizes `line`. Whitespace separates words. A quoted string may hold
/// spaces and the escapes `\n`, `\r`, `\t`, `\"`, `\\` and `\u{1b}`.
pub fn lex(line: &str) -> Result<Vec<Token>, Error> {
    let mut tokens = Vec::new();
    let mut chars = line.chars().peekable();
    while let Some(&next) = chars.peek() {
        if next.is_whitespace() {
            chars.next();
        } else if next == '"' {
            chars.next();
            tokens.push(Token::Quoted(quoted(&mut chars)?));
        } else {
            tokens.push(Token::Word(word(&mut chars)));
        }
    }
    Ok(tokens)
}

fn word(chars: &mut Peekable<Chars<'_>>) -> String {
    let mut word = String::new();
    while let Some(&next) = chars.peek() {
        if next.is_whitespace() {
            break;
        }
        word.push(next);
        chars.next();
    }
    word
}

fn quoted(chars: &mut Peekable<Chars<'_>>) -> Result<String, Error> {
    let mut text = String::new();
    loop {
        match chars.next() {
            Some('"') => return Ok(text),
            Some('\\') => text.push(escape(chars)?),
            Some(other) => text.push(other),
            None => return Err(unterminated()),
        }
    }
}

fn escape(chars: &mut Peekable<Chars<'_>>) -> Result<char, Error> {
    match chars.next() {
        Some('n') => Ok('\n'),
        Some('r') => Ok('\r'),
        Some('t') => Ok('\t'),
        Some('u') => unicode(chars),
        Some('"') => Ok('"'),
        Some('\\') => Ok('\\'),
        Some(other) => Err(Error::new(
            ErrorCode::InvalidCommand,
            format!("unknown escape `\\{other}`"),
        )),
        None => Err(unterminated()),
    }
}

/// Reads the `{1b}` of a `\u{1b}` escape.
fn unicode(chars: &mut Peekable<Chars<'_>>) -> Result<char, Error> {
    let malformed = || {
        Error::new(
            ErrorCode::InvalidCommand,
            "a `\\u` escape is written like `\\u{1b}`",
        )
    };
    if chars.next() != Some('{') {
        return Err(malformed());
    }
    let mut code = 0_u32;
    let mut digits = 0;
    loop {
        match chars.next() {
            Some('}') if digits > 0 => return char::from_u32(code).ok_or_else(malformed),
            Some(digit) if digits < 6 => {
                code = code * 16 + digit.to_digit(16).ok_or_else(malformed)?;
                digits += 1;
            }
            Some(_) | None => return Err(malformed()),
        }
    }
}

fn unterminated() -> Error {
    Error::new(
        ErrorCode::InvalidCommand,
        "a string is missing its closing quote",
    )
}
