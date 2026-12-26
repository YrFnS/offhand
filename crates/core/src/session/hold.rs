//! `hold` and `release` lines: a key or a mouse button that stays down while
//! other lines run.
//!
//! 1. How long. Until its `release` line, and at most until the batch ends,
//!    whatever ends it: its last line, a line that failed, the stop key, the
//!    person's own input or a panic (`Holding`). Between two batches nothing
//!    is down: nobody knows when the next one comes, and what is down is down
//!    for the person's own mouse and keyboard too.
//! 2. Which lines. `plan` reads the whole batch before anything is pressed.
//!    With a key down only lines run that use the pointer or the keyboard, and
//!    `wait` with a time; with a mouse button down no other press. Every other
//!    line may bring another window, or the person's answer, under the key.
//! 3. What they mean. A held Ctrl makes `key w` the shortcut `ctrl+w`, so
//!    `plan` puts what is held into each line, and the safety gate, the
//!    question and the clipboard see the shortcut. What is down already is
//!    not pressed again (`Down::has`). A `move` with a button down ends a
//!    drag, so the gate judges it as a press there.
//! 4. No question. A key that is down would go into the question and change
//!    what the person answers with, so a line that needs their yes is
//!    `refused` while something is held. A `hold` line itself may ask, as
//!    nothing is down yet.
//! 5. Letting go is not checked and never refused. A button that goes up
//!    presses what is under it, so that is judged when it goes down and at
//!    each `move`, and not when it goes up.
//! 6. Only in drive mode: background mode has no key to hold, and neither has
//!    the agent's own desktop. In auto mode every line runs as in drive mode
//!    while something is held.

use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use super::front;
use super::pause::Pause;
use super::stop_key::StopKey;
use crate::actions::{Command, Hold, Key, KeyCombo, Modifiers, NamedKey, Release};
use crate::error::{Error, ErrorCode};
use crate::perception::Element;
use crate::platform::{InputEvent, InputKey, Modifier, Platform, WindowHandle};

/// What the lines of a batch hold down so far, by what they say.
#[derive(Default)]
struct Said {
    modifiers: Modifiers,
    keys: Vec<Key>,
    mouse: bool,
}

/// `batch` with what is held by then in each line, or `invalid_command` when
/// one cannot run so. Nothing was done then.
pub fn plan(batch: &[Command]) -> Result<Cow<'_, [Command]>, Error> {
    let holds = |line: &Command| {
        let inner = plain(line);
        matches!(inner, Command::Hold { .. } | Command::Release { .. })
    };
    if !batch.iter().any(holds) {
        return Ok(Cow::Borrowed(batch));
    }
    let mut said = Said::default();
    let lines = batch.iter().enumerate().map(|(index, line)| {
        let run = said.run(plain(line)).map_err(|why| {
            let why = format!("line {}: {why}, so nothing was done", index + 1);
            Error::new(ErrorCode::InvalidCommand, why)
        })?;
        Ok(if let Command::Named(named) = line {
            named.with(run)
        } else {
            run
        })
    });
    lines.collect::<Result<Vec<_>, _>>().map(Cow::Owned)
}

fn plain(line: &Command) -> &Command {
    if let Command::Named(named) = line {
        named.line()
    } else {
        line
    }
}

impl Said {
    fn any(&self) -> bool {
        self.mouse || !self.keys.is_empty() || !self.modifiers.is_empty()
    }

    /// `line` as it runs now, and what it holds or lets go of noted.
    fn run(&mut self, line: &Command) -> Result<Command, String> {
        let mut run = line.clone();
        let holds = matches!(line, Command::Hold { .. } | Command::Release { .. });
        if !holds && !self.any() {
            return Ok(run);
        }
        match &mut run {
            Command::Hold { what } => self.hold(what)?,
            Command::Release { what } => self.release(*what)?,
            Command::Key { presses } => {
                for press in presses {
                    if self.keys.contains(&press.combo.key) {
                        return Err(format!("`{}` is held down already", press.combo.key));
                    }
                    press.combo.modifiers = press.combo.modifiers.with(self.modifiers);
                }
            }
            Command::Move { drops, .. } => *drops = self.mouse,
            Command::Click { modifiers, .. } if !self.mouse => {
                *modifiers = modifiers.with(self.modifiers);
            }
            Command::Drag { .. } | Command::Scroll { .. } if !self.mouse => {}
            Command::Wait { .. } | Command::Shape(_) | Command::Clear => {}
            Command::Click { .. }
            | Command::Drag { .. }
            | Command::Scroll { .. }
            | Command::Type { .. }
            | Command::Set { .. }
            | Command::Focus { .. }
            | Command::State { .. }
            | Command::Window { .. }
            | Command::Open { .. }
            | Command::Close { .. }
            | Command::Upload { .. }
            | Command::Clipboard { .. }
            | Command::WaitFor { .. }
            | Command::Named(_)
            | Command::Confirm { .. } => {
                let (what, runs) = if self.mouse {
                    ("a mouse button", "`move`, `key`")
                } else {
                    ("a key", "`click`, `move`, `drag`, `scroll`, `key`")
                };
                return Err(format!(
                    "`{line}` cannot run while {what} is held, only {runs} and `wait` with a \
                     time can; put a `release` line before it"
                ));
            }
        }
        Ok(run)
    }

    fn hold(&mut self, what: &mut Hold) -> Result<(), String> {
        match what {
            Hold::Keys(modifiers) => {
                let both = common(self.modifiers, *modifiers);
                if !both.is_empty() {
                    return Err(format!("`{both}` is held down already"));
                }
                self.modifiers = self.modifiers.with(*modifiers);
            }
            Hold::Key(KeyCombo { modifiers, key }) => {
                if self.keys.contains(key) {
                    return Err(format!("`{key}` is held down already"));
                }
                if *key == Key::Named(NamedKey::Enter) {
                    let why = "`enter` held down presses whatever gets the keyboard next, again \
                               and again; use `key enter`";
                    return Err(why.to_owned());
                }
                *modifiers = self.modifiers;
                self.keys.push(*key);
            }
            Hold::Mouse { .. } if self.mouse => {
                return Err("a mouse button is held down already".to_owned());
            }
            Hold::Mouse { .. } => self.mouse = true,
        }
        Ok(())
    }

    fn release(&mut self, what: Release) -> Result<(), String> {
        let held = match what {
            Release::All => self.any(),
            Release::Keys(modifiers) => common(self.modifiers, modifiers) == modifiers,
            Release::Key(key) => self.keys.contains(&key),
            Release::Mouse => self.mouse,
        };
        if !held {
            return Err(format!(
                "`{what}` finds nothing to let go of: no line before it in this batch holds that \
                 down, and the end of a batch lets go of everything"
            ));
        }
        match what {
            Release::All => *self = Self::default(),
            Release::Keys(modifiers) => self.modifiers = without(self.modifiers, modifiers),
            Release::Key(key) => self.keys.retain(|held| *held != key),
            Release::Mouse => self.mouse = false,
        }
        Ok(())
    }
}

const fn common(one: Modifiers, other: Modifiers) -> Modifiers {
    Modifiers {
        ctrl: one.ctrl && other.ctrl,
        shift: one.shift && other.shift,
        alt: one.alt && other.alt,
        meta: one.meta && other.meta,
    }
}

const fn without(one: Modifiers, other: Modifiers) -> Modifiers {
    Modifiers {
        ctrl: one.ctrl && !other.ctrl,
        shift: one.shift && !other.shift,
        alt: one.alt && !other.alt,
        meta: one.meta && !other.meta,
    }
}

/// The key of each modifier, in the order they are pressed.
pub(super) fn keys_of(modifiers: Modifiers) -> Vec<InputKey> {
    let all = [
        (modifiers.ctrl, Modifier::Ctrl),
        (modifiers.shift, Modifier::Shift),
        (modifiers.alt, Modifier::Alt),
        (modifiers.meta, Modifier::Meta),
    ];
    let held = all.into_iter().filter(|(held, _)| *held);
    held.map(|(_, modifier)| InputKey::Modifier(modifier))
        .collect()
}

/// The events that press `keys`.
pub(super) fn downs(keys: Vec<InputKey>) -> Vec<InputEvent> {
    keys.into_iter().map(InputEvent::KeyDown).collect()
}

/// How long a `wait` line goes between two looks at the window in front.
const LOOK: Duration = Duration::from_millis(50);

/// A `wait` line of drive mode. While something is down, `window` has to stay
/// in front: a key goes to the one that is.
pub(super) fn through(
    platform: &mut dyn Platform,
    window: Option<WindowHandle>,
    time: Duration,
    (stop_key, person, sleep): (&mut StopKey, &mut Pause, &mut dyn FnMut(Duration)),
) -> Result<(), Error> {
    let window = window.filter(|_| person.down.any());
    let mut left = time;
    while !left.is_zero() {
        let part = left.min(LOOK);
        person.wait(platform, stop_key, part, &mut *sleep)?;
        if let Some(window) = window {
            front::check(platform, window, (&[], 0))?;
        }
        left -= part;
    }
    Ok(())
}

/// `refused` for a `hold` line that would press `on`, which has the keyboard,
/// again and again: a key that is down repeats, on some systems.
pub(super) fn offered(command: &Command, on: Option<&Element>) -> Result<(), Error> {
    let space = Key::Named(NamedKey::Space);
    let holds = matches!(command, Command::Hold { what: Hold::Key(combo) } if combo.key == space);
    if holds && on.is_some_and(|on| on.capabilities.press) {
        return Err(Error::new(
            ErrorCode::Refused,
            "the element that has the keyboard is one that Space presses, and a held Space would \
             press it again and again; use `key space`",
        ));
    }
    Ok(())
}

/// `refused` for a line that would hold `stop_key` down: the person's own
/// press of it would then not show.
pub(super) fn leaves(stop_key: Option<Key>, command: &Command) -> Result<(), Error> {
    if let Command::Hold {
        what: Hold::Key(KeyCombo { key, .. }),
    } = command
        && stop_key == Some(*key)
    {
        return Err(Error::new(
            ErrorCode::Refused,
            format!("`{key}` is the key the person stops this session with, so no line holds it"),
        ));
    }
    Ok(())
}

/// What a line is told that needs the person's yes while something is held.
pub(super) fn unasked(error: Error) -> Error {
    if error.code != ErrorCode::NeedsConfirm {
        return error;
    }
    let why = "this needs the yes of the person at the machine, and nobody is asked while a key \
               or a mouse button is held";
    Error::new(
        ErrorCode::Refused,
        format!(
            "{why}; run it in a batch that holds nothing: {}",
            error.message
        ),
    )
}

/// The release owed for each key and button that `hold` lines have down now,
/// oldest first. A clone is the same list.
#[derive(Clone, Default)]
pub(super) struct Down(Rc<RefCell<Vec<InputEvent>>>);

impl Down {
    pub fn any(&self) -> bool {
        !self.0.borrow().is_empty()
    }

    pub fn button(&self) -> bool {
        let button = |owed: &InputEvent| matches!(owed, InputEvent::ButtonUp(_));
        self.0.borrow().iter().any(button)
    }

    /// Whether `event` presses or lets go of a key that a `hold` line has
    /// down, as a shortcut does that is written with it: that is not posted.
    pub fn has(&self, event: &InputEvent) -> bool {
        let up = if let InputEvent::KeyDown(key) = event {
            &InputEvent::KeyUp(*key)
        } else {
            event
        };
        self.0.borrow().contains(up)
    }

    pub fn owe(&self, mut releases: Vec<InputEvent>) {
        self.0.borrow_mut().append(&mut releases);
    }

    /// Lets go of what `what` names, newest first. One that fails stays owed.
    pub fn release(&self, platform: &mut dyn Platform, what: Release) -> Result<(), Error> {
        let named = |event: &InputEvent| match (what, event) {
            (Release::All, _) | (Release::Mouse, InputEvent::ButtonUp(_)) => true,
            (Release::Keys(modifiers), InputEvent::KeyUp(key)) => keys_of(modifiers).contains(key),
            (Release::Key(key), InputEvent::KeyUp(up)) => *up == InputKey::Key(key),
            (Release::Keys(_) | Release::Key(_) | Release::Mouse, _) => false,
        };
        // Not borrowed while the platform is called.
        let owed: Vec<InputEvent> = self.0.borrow().iter().rev().cloned().collect();
        let mut ended = Ok(());
        for event in owed.into_iter().filter(named) {
            match platform.input(&event) {
                Ok(()) => self.0.borrow_mut().retain(|owed| *owed != event),
                Err(error) => ended = Err(error),
            }
        }
        ended
    }
}

/// The platform while a batch runs that may hold something. Dropping it lets
/// go of everything, so that every way out of the batch does.
pub(super) struct Holding<'a> {
    platform: &'a mut dyn Platform,
    down: Down,
}

impl<'a> Holding<'a> {
    pub fn new(platform: &'a mut dyn Platform, down: Down) -> Self {
        Self { platform, down }
    }

    pub fn platform(&mut self) -> &mut dyn Platform {
        self.platform
    }

    pub fn let_go(&mut self) {
        if !self.down.any() {
            return;
        }
        // One that failed is tried once more. Nothing more can be done about
        // one that the system refuses twice.
        if self.down.release(self.platform, Release::All).is_err() {
            let _ = self.down.release(self.platform, Release::All);
        }
        self.down.0.borrow_mut().clear();
    }
}

impl Drop for Holding<'_> {
    fn drop(&mut self) {
        self.let_go();
    }
}
