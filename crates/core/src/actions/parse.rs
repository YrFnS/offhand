//! Turns command lines into [`Command`] values.

use std::vec::IntoIter;

use super::command::{Button, Command, Direction, StateVerb, Target};
use super::key::{KeyPress, Modifiers};
use super::lex::{Token, lex};
use crate::error::{Error, ErrorCode};

/// Parses a batch: one command per line, blank lines skipped. More than
/// `max_lines` commands is an error.
pub fn parse_batch(text: &str, max_lines: usize) -> Result<Vec<Command>, Error> {
    let mut commands = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        if commands.len() == max_lines {
            return Err(invalid(format!(
                "the batch holds more than {max_lines} commands"
            )));
        }
        let command =
            parse_line(line).map_err(|error| error.context(format!("line {}", index + 1)))?;
        commands.push(command);
    }
    Ok(commands)
}

/// Parses one command line.
pub fn parse_line(line: &str) -> Result<Command, Error> {
    let mut args = Args {
        tokens: lex(line)?.into_iter(),
    };
    let verb = args.word("a command")?;
    let command = match verb.as_str() {
        "click" => click(&mut args)?,
        "move" => Command::Move {
            target: args.target()?,
        },
        "drag" => Command::Drag {
            from: args.target()?,
            to: args.target()?,
        },
        "scroll" => scroll(&mut args)?,
        "type" => Command::Type {
            text: args.quoted("the text to type")?,
        },
        "set" => Command::Set {
            element: args.element()?,
            value: args.quoted("the new value")?,
        },
        "key" => key(&mut args)?,
        "focus" => Command::Focus {
            element: args.element()?,
        },
        "open" => Command::Open {
            what: args.quoted("an app name or address")?,
        },
        "wait" => Command::Wait {
            millis: number(&args.word("a time in milliseconds")?)?,
        },
        "confirm" => Command::Confirm {
            question: args.quoted("a question")?,
        },
        other => {
            let known = StateVerb::ALL.into_iter().find(|verb| verb.word() == other);
            let verb = known.ok_or_else(|| invalid(format!("unknown command `{other}`")))?;
            Command::State {
                verb,
                element: args.element()?,
            }
        }
    };
    args.finish()?;
    Ok(command)
}

fn click(args: &mut Args) -> Result<Command, Error> {
    let target = args.target()?;
    let mut button = Button::Left;
    let mut double = false;
    let mut modifiers = Modifiers::default();
    while let Some(option) = args.optional_word()? {
        match option.as_str() {
            "left" => button = Button::Left,
            "right" => button = Button::Right,
            "middle" => button = Button::Middle,
            "double" => double = true,
            other => {
                let held = Modifiers::parse(other)
                    .ok_or_else(|| invalid(format!("unknown click option `{other}`")))?;
                modifiers = modifiers.with(held);
            }
        }
    }
    Ok(Command::Click {
        target,
        button,
        double,
        modifiers,
    })
}

fn scroll(args: &mut Args) -> Result<Command, Error> {
    let first = args.word("a target or a direction")?;
    let (target, direction) = match direction(&first) {
        Some(direction) => (None, direction),
        None => {
            let second = args.word("a direction")?;
            let direction = direction(&second)
                .ok_or_else(|| invalid(format!("unknown direction `{second}`")))?;
            (Some(target(&first)?), direction)
        }
    };
    let amount = match args.optional_word()? {
        Some(amount) => Some(number(&amount)?),
        None => None,
    };
    Ok(Command::Scroll {
        target,
        direction,
        amount,
    })
}

fn key(args: &mut Args) -> Result<Command, Error> {
    let mut presses = vec![KeyPress::parse(&args.word("a key")?)?];
    while let Some(next) = args.optional_word()? {
        presses.push(KeyPress::parse(&next)?);
    }
    Ok(Command::Key { presses })
}

fn direction(word: &str) -> Option<Direction> {
    match word {
        "up" => Some(Direction::Up),
        "down" => Some(Direction::Down),
        "left" => Some(Direction::Left),
        "right" => Some(Direction::Right),
        _ => None,
    }
}

fn target(word: &str) -> Result<Target, Error> {
    if let Some(id) = word.strip_prefix('#') {
        return Ok(Target::Element(number(id)?));
    }
    let (x, y) = word
        .split_once(',')
        .ok_or_else(|| invalid(format!("`{word}` is not a target; use `#12` or `640,400`")))?;
    Ok(Target::Point {
        x: number(x)?,
        y: number(y)?,
    })
}

fn number(text: &str) -> Result<u32, Error> {
    text.parse()
        .map_err(|_| invalid(format!("`{text}` is not a whole number")))
}

fn invalid(message: String) -> Error {
    Error::new(ErrorCode::InvalidCommand, message)
}

/// The tokens of one line, read left to right.
struct Args {
    tokens: IntoIter<Token>,
}

impl Args {
    fn word(&mut self, expected: &str) -> Result<String, Error> {
        match self.tokens.next() {
            Some(Token::Word(word)) => Ok(word),
            Some(Token::Quoted(text)) => Err(invalid(format!(
                "expected {expected}, found the string \"{text}\""
            ))),
            None => Err(invalid(format!("expected {expected}"))),
        }
    }

    fn optional_word(&mut self) -> Result<Option<String>, Error> {
        match self.tokens.next() {
            Some(Token::Word(word)) => Ok(Some(word)),
            Some(Token::Quoted(text)) => Err(invalid(format!("unexpected string \"{text}\""))),
            None => Ok(None),
        }
    }

    fn quoted(&mut self, expected: &str) -> Result<String, Error> {
        match self.tokens.next() {
            Some(Token::Quoted(text)) => Ok(text),
            Some(Token::Word(word)) => Err(invalid(format!(
                "expected {expected} in quotes, found `{word}`"
            ))),
            None => Err(invalid(format!("expected {expected} in quotes"))),
        }
    }

    fn target(&mut self) -> Result<Target, Error> {
        target(&self.word("a target")?)
    }

    fn element(&mut self) -> Result<u32, Error> {
        let word = self.word("an element such as `#12`")?;
        let id = word
            .strip_prefix('#')
            .ok_or_else(|| invalid(format!("`{word}` is not an element; use `#12`")))?;
        number(id)
    }

    fn finish(&mut self) -> Result<(), Error> {
        match self.tokens.next() {
            Some(Token::Word(extra)) => Err(invalid(format!("unexpected `{extra}`"))),
            Some(Token::Quoted(extra)) => Err(invalid(format!("unexpected string \"{extra}\""))),
            None => Ok(()),
        }
    }
}
