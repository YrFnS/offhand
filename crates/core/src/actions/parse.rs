//! Turns command lines into [`Command`] values.

use std::iter::Peekable;
use std::vec::IntoIter;

use super::command::{
    Button, Clip, Command, Direction, StateVerb, Target, WINDOW_SIDE_LEAST, WindowChange,
};
use super::hold::{self, Hold};
use super::key::{KeyPress, Modifiers};
use super::lex::{Token, lex};
use super::name::Name;
use super::shape::{Shape, ShapeKind};
use crate::error::{Error, ErrorCode};
use crate::perception::Role;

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
        tokens: lex(line)?.into_iter().peekable(),
        names: Vec::new(),
    };
    let verb = args.word("a command")?;
    let command = match verb.as_str() {
        "click" => click(&mut args)?,
        "move" => Command::Move {
            target: args.target()?,
            drops: false,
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
        "hold" => Command::Hold {
            what: hold(&mut args)?,
        },
        "release" => Command::Release {
            what: hold::release(args.optional_word()?.as_deref())?,
        },
        "focus" => Command::Focus {
            element: args.element()?,
        },
        "window" => Command::Window {
            change: window(&mut args)?,
        },
        "open" => Command::Open {
            what: args.quoted("an app name or address")?,
        },
        "close" => Command::Close {
            app: args.filled("the name of the app to close")?,
        },
        "upload" => Command::Upload {
            path: args.filled("the whole path of the file")?,
        },
        "clipboard" => Command::Clipboard {
            does: clipboard(&mut args)?,
        },
        "wait" => wait(&mut args)?,
        "confirm" => Command::Confirm {
            question: args.quoted("a question")?,
        },
        "clear" => Command::Clear,
        other if let Some(kind) = ShapeKind::parse(other) => {
            Command::Shape(Shape::read(kind, &mut args)?)
        }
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
    let mut names = args.names.into_iter();
    let mut next = || names.next().flatten();
    Ok(command.with_names([next(), next()]))
}

/// What follows `wait`: a time, or a text and then `gone`, a time, or both.
fn wait(args: &mut Args) -> Result<Command, Error> {
    if !matches!(args.tokens.peek(), Some(Token::Quoted(_))) {
        let millis = number(&args.word("a time in milliseconds")?)?;
        return Ok(Command::Wait { millis });
    }
    let text = args.filled("the text to wait for")?;
    let mut time = args.optional_word()?;
    let gone = time.as_deref() == Some("gone");
    if gone {
        time = args.optional_word()?;
    }
    Ok(Command::WaitFor {
        text,
        gone,
        millis: time.map(|time| number(&time)).transpose()?,
    })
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
    let first = match args.tokens.peek() {
        Some(Token::Word(word)) => Direction::parse(word),
        Some(Token::Quoted(_)) => None,
        None => return Err(invalid("expected a target or a direction".to_owned())),
    };
    let (target, direction) = match first {
        Some(direction) => {
            args.word("a direction")?;
            (None, direction)
        }
        None => {
            let target = args.target();
            let second = args.word("a direction")?;
            let direction = Direction::parse(&second)
                .ok_or_else(|| invalid(format!("unknown direction `{second}`")))?;
            (Some(target?), direction)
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

fn hold(args: &mut Args) -> Result<Hold, Error> {
    let word = args.word("a key or `mouse`")?;
    if word != "mouse" {
        return hold::hold(&word);
    }
    let target = args.target()?;
    let button = match args.optional_word()?.as_deref() {
        None | Some("left") => Button::Left,
        Some("right") => Button::Right,
        Some("middle") => Button::Middle,
        Some(other) => return Err(invalid(format!("unknown mouse button `{other}`"))),
    };
    Ok(Hold::Mouse { target, button })
}

/// What follows `window`: a word, and for `move` a screen point, which may
/// lie left of or above the main display, and for `resize` a size of at
/// least `WINDOW_SIDE_LEAST` each way.
fn window(args: &mut Args) -> Result<WindowChange, Error> {
    let verb = args.word("front, move, resize, minimize, maximize or restore")?;
    Ok(match verb.as_str() {
        "front" => WindowChange::Front,
        "minimize" => WindowChange::Minimize,
        "maximize" => WindowChange::Maximize,
        "restore" => WindowChange::Restore,
        "move" => {
            let word = args.word("a screen point such as `100,80`")?;
            let place = word.split_once(',').and_then(|(x, y)| {
                let (x, y) = (x.parse().ok()?, y.parse().ok()?);
                Some(WindowChange::Move { x, y })
            });
            place.ok_or_else(|| {
                invalid(format!(
                    "`{word}` is not a screen point; use two whole numbers, as in `100,80`"
                ))
            })?
        }
        "resize" => {
            let word = args.word("a size such as `900x600`")?;
            let size = word.split_once('x').and_then(|(width, height)| {
                let (width, height) = (width.parse().ok()?, height.parse().ok()?);
                Some(WindowChange::Resize { width, height })
            });
            let size = size.ok_or_else(|| {
                invalid(format!(
                    "`{word}` is not a size; use a width and a height, as in `900x600`"
                ))
            })?;
            if let WindowChange::Resize { width, height } = size
                && (width < WINDOW_SIDE_LEAST || height < WINDOW_SIDE_LEAST)
            {
                return Err(invalid(format!(
                    "`{word}` is too small: a window is resized to at least \
                     {WINDOW_SIDE_LEAST}x{WINDOW_SIDE_LEAST}, since less would show too little \
                     of it for anybody to see it or bring it back"
                )));
            }
            size
        }
        other => {
            return Err(invalid(format!(
                "unknown window command `{other}`; use front, move, resize, minimize, maximize \
                 or restore"
            )));
        }
    })
}

fn clipboard(args: &mut Args) -> Result<Clip, Error> {
    match args.word("get, set or clear")?.as_str() {
        "get" => Ok(Clip::Get),
        "set" => Ok(Clip::Set(args.quoted("the text to put there")?)),
        "clear" => Ok(Clip::Clear),
        other => Err(invalid(format!(
            "unknown clipboard command `{other}`; use get, set or clear"
        ))),
    }
}

fn target(word: &str) -> Result<Target, Error> {
    if let Some(id) = word.strip_prefix('#') {
        return Ok(Target::Element(number(id)?));
    }
    let (x, y) = word.split_once(',').ok_or_else(|| {
        invalid(format!(
            "`{word}` is not a target; use `#12`, its name in quotes or `640,400`"
        ))
    })?;
    Ok(Target::Point {
        x: number(x)?,
        y: number(y)?,
    })
}

fn number(text: &str) -> Result<u32, Error> {
    text.parse()
        .map_err(|_| invalid(format!("`{text}` is not a whole number")))
}

pub(super) fn invalid(message: String) -> Error {
    Error::new(ErrorCode::InvalidCommand, message)
}

pub(super) struct Args {
    tokens: Peekable<IntoIter<Token>>,
    /// For each target and each element read so far, what the line calls
    /// it, when that is not its number or a point.
    names: Vec<Option<Name>>,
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

    pub(super) fn optional_word(&mut self) -> Result<Option<String>, Error> {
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

    /// `quoted`, with something in the quotes: no text and no name is empty.
    pub(super) fn filled(&mut self, expected: &str) -> Result<String, Error> {
        let text = self.quoted(expected)?;
        if text.trim().is_empty() {
            return Err(invalid(format!("expected {expected}, found empty quotes")));
        }
        Ok(text)
    }

    /// A text in quotes, where one comes next.
    pub(super) fn optional_text(&mut self) -> Result<Option<String>, Error> {
        match self.tokens.peek() {
            Some(Token::Quoted(_)) => self.filled("the text of the shape").map(Some),
            Some(Token::Word(_)) | None => Ok(None),
        }
    }

    /// Reads the name of an element, with or without its role in front,
    /// into `names`. False, with nothing read, when none comes next.
    fn name(&mut self) -> Result<bool, Error> {
        let role = match self.tokens.peek() {
            Some(Token::Quoted(_)) => None,
            Some(Token::Word(word)) => match Role::parse(word) {
                Some(role) => Some(role),
                None => return Ok(false),
            },
            None => return Ok(false),
        };
        if role.is_some() {
            self.tokens.next();
        }
        let what = role.map_or("element", Role::word);
        let text = self.filled(&format!("the name of the {what}"))?;
        self.names.push(Some(Name { role, text }));
        Ok(true)
    }

    /// An element or a point. An element called by its name has the number
    /// 0 here, and the name goes to `names`.
    fn target(&mut self) -> Result<Target, Error> {
        if self.name()? {
            return Ok(Target::Element(0));
        }
        self.names.push(None);
        target(&self.word("a target")?)
    }

    pub(super) fn element(&mut self) -> Result<u32, Error> {
        if self.name()? {
            return Ok(0);
        }
        self.names.push(None);
        let word = self.word("an element such as `#12`")?;
        let id = word.strip_prefix('#').ok_or_else(|| {
            invalid(format!(
                "`{word}` is not an element; use `#12` or its name in quotes"
            ))
        })?;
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
