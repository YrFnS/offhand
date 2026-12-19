//! Typed text, whatever the keyboard layout, through XTEST.
//!
//! X has no event that carries a character: a key goes down, and the app
//! reads what it gives from the keyboard's layout. So each character is
//! typed by a key that gives it: one of the layout's own, alone where it
//! gives the character with nothing held and with Shift where it gives it
//! on its second level; otherwise a spare key, one the layout gives
//! nothing on, is lent the character's keysym for the press and given its
//! own list back afterwards (`Undo`), on every way out, a panic included.
//!
//! The lent key is given back after `drive.type_pause_millis`, the wait
//! after each character: an app reads what a key gives when it handles
//! the press, from the layout it asked the server for after the change,
//! and an app slower than that wait may read the key as given back, and
//! type nothing (see `PLAN.md`, Open questions). Changing the layout
//! tells every app of the change; no key of a keyboard is a spare key, so
//! none the person presses gives anything else meanwhile.
//!
//! The whole text is laid out first, so a character that cannot be typed
//! stops the line with nothing typed, as on Windows. And the keyboard is
//! read first: a modifier held or locked (Caps Lock on a letter) would
//! change what a key gives, or make it a shortcut, so the line is refused
//! with nothing typed.

use std::thread::sleep;
use std::time::Duration;

use offhand_core::error::{Error, ErrorCode};
use x11rb::connection::Connection;
use x11rb::errors::ReplyError;
use x11rb::protocol::xproto::{ConnectionExt as _, KEY_PRESS_EVENT, KEY_RELEASE_EVENT};

use crate::input::fake;
use crate::keysym::{self, NO_SYMBOL, NUM_LOCK, SHIFT_L};
use crate::person::{Kind, Posts};
use crate::x11::{Desktop, lost};

/// The keyboard's layout: for each key from the code `first` up, the
/// `per` keysyms it lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Layout {
    pub(crate) first: u8,
    pub(crate) per: usize,
    pub(crate) names: Vec<u32>,
}

impl Layout {
    /// The layout as it is now.
    pub(crate) fn read(desktop: &Desktop) -> Result<Self, Error> {
        let setup = desktop.conn().setup();
        let (first, last) = (setup.min_keycode, setup.max_keycode);
        let count = last.saturating_sub(first).saturating_add(1);
        let asked = desktop.conn().get_keyboard_mapping(first, count);
        let layout = asked.map_err(lost)?.reply().map_err(lost)?;
        Ok(Self {
            first,
            per: usize::from(layout.keysyms_per_keycode),
            names: layout.keysyms,
        })
    }

    /// Each key's code and the keysyms it lists.
    fn keys(&self) -> impl Iterator<Item = (u8, &[u32])> {
        let per = self.per.max(1);
        let keys = if self.per == 0 { &[][..] } else { &self.names };
        (self.first..=u8::MAX).zip(keys.chunks(per))
    }

    /// The keysyms the key `code` lists.
    pub(crate) fn of(&self, code: u8) -> Option<&[u32]> {
        self.keys()
            .find(|(at, _)| *at == code)
            .map(|(_, names)| names)
    }

    /// The key that gives `keysym`, and whether Shift is held for it: a
    /// key that gives it alone comes before one that gives it with Shift.
    pub(crate) fn key_for(&self, keysym: u32) -> Option<(u8, bool)> {
        let on = |level: usize| {
            let mut keys = self.keys();
            keys.find(|(_, names)| keysym::same(keysym::levels(names)[level], keysym))
        };
        on(0)
            .map(|(code, _)| (code, false))
            .or_else(|| on(1).map(|(code, _)| (code, true)))
    }

    /// The last key that lists no keysym, which no keyboard's key is.
    pub(crate) fn spare(&self) -> Option<u8> {
        let empty = |names: &[u32]| names.iter().all(|name| *name == NO_SYMBOL);
        self.keys()
            .filter(|(_, names)| empty(names))
            .last()
            .map(|(code, _)| code)
    }
}

/// How one character is typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stroke {
    /// A key of the layout, alone or with Shift held.
    Key { code: u8, shift: bool },
    /// The spare key, lent the keysym for the press.
    Lent { keysym: u32 },
}

/// The stroke for `keysym` on `layout`.
pub(crate) fn stroke(layout: &Layout, keysym: u32) -> Stroke {
    layout
        .key_for(keysym)
        .map_or(Stroke::Lent { keysym }, |(code, shift)| Stroke::Key {
            code,
            shift,
        })
}

/// The names of the modifiers, in the order of their bits.
const MODIFIERS: [&str; 8] = [
    "Shift", "Lock", "Control", "Mod1", "Mod2", "Mod3", "Mod4", "Mod5",
];

/// The modifiers of `mask` that would change a typed character: every one
/// held or locked but Num Lock's (`num_lock`, the number of its bit),
/// which changes only the number pad, and Lock, Caps Lock, where the text
/// has no letter with a case (`cased`).
pub(crate) fn in_the_way(mask: u16, num_lock: Option<usize>, cased: bool) -> Vec<&'static str> {
    let set = |at: &usize| mask & (1 << at) != 0;
    let matters = |at: &usize| Some(*at) != num_lock && (*at != 1 || cased);
    (0..MODIFIERS.len())
        .filter(|at| set(at) && matters(at))
        .map(|at| MODIFIERS[at])
        .collect()
}

/// The number of the modifier that Num Lock is, in a modifier mapping
/// of `per` keys to a modifier: the one with a key that lists Num Lock.
pub(crate) fn num_lock(modifiers: &[u8], per: usize, layout: &Layout) -> Option<usize> {
    let lists = |code: &u8| {
        layout
            .of(*code)
            .is_some_and(|names| names.contains(&NUM_LOCK))
    };
    modifiers
        .chunks(per.max(1))
        .position(|keys| keys.iter().any(lists))
}

/// A text laid out for typing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Typing {
    strokes: Vec<Stroke>,
    /// The key of Shift, where a stroke holds it.
    shift: Option<u8>,
    /// The spare key and what it lists, where a stroke lends it.
    spare: Option<(u8, Vec<u32>)>,
}

impl Typing {
    /// Lays out `text` on the layout and the modifiers as they are now.
    /// Nothing is posted.
    pub(crate) fn plan(desktop: &Desktop, text: &str) -> Result<Self, Error> {
        let keysyms: Vec<u32> = text.chars().map(keysym::of).collect::<Result<_, _>>()?;
        let layout = Layout::read(desktop)?;
        let asked = desktop.conn().get_modifier_mapping().map_err(lost)?;
        let modifiers = asked.reply().map_err(lost)?;
        let per = usize::from(modifiers.keycodes_per_modifier());
        let num_lock = num_lock(&modifiers.keycodes, per, &layout);
        let pointer = desktop.conn().query_pointer(desktop.root).map_err(lost)?;
        let mask = u16::from(pointer.reply().map_err(lost)?.mask);
        let held = in_the_way(mask, num_lock, text.chars().any(keysym::cased));
        if !held.is_empty() {
            return Err(Error::new(
                ErrorCode::Refused,
                format!(
                    "the keyboard has {} held or locked, which changes what a typed key gives \
                     or makes it a shortcut, so offhand typed nothing; let go of it or turn \
                     Caps Lock off, then type again",
                    held.join(", ")
                ),
            ));
        }
        Self::lay_out(&layout, &keysyms)
    }

    /// The strokes of `keysyms` on `layout`: `unsupported` where a stroke
    /// needs Shift or a spare key that the layout has not.
    pub(crate) fn lay_out(layout: &Layout, keysyms: &[u32]) -> Result<Self, Error> {
        let strokes: Vec<Stroke> = keysyms.iter().map(|k| stroke(layout, *k)).collect();
        let shifts = strokes
            .iter()
            .any(|stroke| matches!(stroke, Stroke::Key { shift: true, .. }));
        let lends = strokes
            .iter()
            .any(|stroke| matches!(stroke, Stroke::Lent { .. }));
        let shift = match (shifts, layout.key_for(SHIFT_L)) {
            (false, _) => None,
            (true, Some((code, false))) => Some(code),
            (true, Some((_, true)) | None) => return Err(no_key("Shift")),
        };
        let spare = match (lends, layout.spare()) {
            (false, _) => None,
            (true, Some(code)) => layout.of(code).map(|own| (code, own.to_vec())),
            (true, None) => return Err(no_key("a spare key to lend a character to")),
        };
        Ok(Self {
            strokes,
            shift,
            spare,
        })
    }

    /// The key presses the text makes, for the watch on the person's input.
    pub(crate) fn posts(&self) -> Posts {
        let shifted = |stroke: &&Stroke| matches!(stroke, Stroke::Key { shift: true, .. });
        let presses = self.strokes.len() + self.strokes.iter().filter(shifted).count();
        (Kind::Key, u64::try_from(presses).unwrap_or(u64::MAX))
    }

    /// Types the text, waiting `pause` after each character. The first
    /// character that fails ends the text there.
    pub(crate) fn post(&self, desktop: &Desktop, pause: Duration) -> Result<(), Error> {
        self.strokes.iter().try_for_each(|stroke| {
            match (stroke, self.shift, &self.spare) {
                (Stroke::Key { code, shift: false }, _, _) => tap(desktop, *code)?,
                (Stroke::Key { code, shift: true }, Some(shift), _) => {
                    let held = press(desktop, shift)?;
                    tap(desktop, *code)?;
                    held.now()?;
                }
                (Stroke::Lent { keysym }, _, Some((spare, own))) => {
                    let lent = Undo::new(|| remap(desktop, *spare, own));
                    remap(desktop, *spare, &keysym::lent(own.len(), *keysym))?;
                    tap(desktop, *spare)?;
                    // The app reads the key while it is lent.
                    sleep(pause);
                    return lent.now();
                }
                (Stroke::Key { shift: true, .. }, None, _) | (Stroke::Lent { .. }, _, None) => {
                    return Err(no_key("the key this character needs"));
                }
            }
            sleep(pause);
            Ok(())
        })
    }
}

fn no_key(what: &str) -> Error {
    Error::new(
        ErrorCode::Unsupported,
        format!(
            "the keyboard layout of this X server has no {what}, so offhand cannot type this \
             text there; nothing was typed"
        ),
    )
}

/// Something to undo on every way out: when `now` is called, or else when
/// the guard is dropped, a panic included. Its error is seen only through
/// `now`.
pub(crate) struct Undo<F: FnMut() -> Result<(), Error>> {
    undo: F,
    done: bool,
}

impl<F: FnMut() -> Result<(), Error>> Undo<F> {
    pub(crate) const fn new(undo: F) -> Self {
        Self { undo, done: false }
    }

    /// Undoes now, and says whether that worked.
    pub(crate) fn now(mut self) -> Result<(), Error> {
        self.done = true;
        (self.undo)()
    }
}

impl<F: FnMut() -> Result<(), Error>> Drop for Undo<F> {
    fn drop(&mut self) {
        if !self.done {
            self.done = true;
            _ = (self.undo)();
        }
    }
}

/// Presses the key `code`, and gives the guard that lets it go. A release
/// of a key that did not go down changes nothing, so one is sent also
/// where the press failed.
fn press(desktop: &Desktop, code: u8) -> Result<Undo<impl FnMut() -> Result<(), Error>>, Error> {
    let up = Undo::new(move || fake(desktop, KEY_RELEASE_EVENT, code, 0, 0));
    fake(desktop, KEY_PRESS_EVENT, code, 0, 0)?;
    Ok(up)
}

/// A press of the key `code` and its release.
fn tap(desktop: &Desktop, code: u8) -> Result<(), Error> {
    press(desktop, code)?.now()
}

/// Gives the key `code` the keysyms `names`, one for each level.
fn remap(desktop: &Desktop, code: u8, names: &[u32]) -> Result<(), Error> {
    let per = u8::try_from(names.len()).map_err(|_| {
        Error::new(
            ErrorCode::Io,
            "a key of the layout lists more keysyms than X allows",
        )
    })?;
    let sent = desktop.conn().change_keyboard_mapping(1, code, per, names);
    sent.map_err(lost)?.check().map_err(|error| match error {
        ReplyError::X11Error(error) => Error::new(
            ErrorCode::Io,
            format!(
                "the X server did not change the keyboard layout for a typed character: {error:?}"
            ),
        ),
        ReplyError::ConnectionError(error) => lost(error),
    })
}
