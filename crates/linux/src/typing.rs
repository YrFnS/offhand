//! Typed text, whatever the keyboard layout, through XTEST.
//!
//! X has no event that carries a character: a key goes down, and the app
//! reads what it gives from the keyboard's layout. So each character is
//! typed by a key that gives it in the group of the layout that is active
//! at that moment: one of the layout's own, alone where it gives the
//! character with nothing held and with Shift where it gives it on its
//! second level; otherwise a spare key that is lent the character's
//! keysym (`lend`).
//!
//! Core sends a line one character at a time, and each is laid out when
//! it comes: on the layout, the modifiers and the group as they are then.
//! So a group that changes between two characters, or one latched for the
//! next key alone, changes which key the next character is typed on and
//! not what is typed. The server's core protocol tells what a key gives
//! in the first two groups only: with the third or the fourth active the
//! character is `unsupported`. A modifier held or locked (Caps Lock on a
//! letter) would change what a key gives, or make it a shortcut, so the
//! character is refused. Either way that character and the rest of the
//! line are not typed, and what the line has before it was.
//!
//! After each character comes the wait `drive.type_pause_millis`, as on
//! Windows: it paces the keys for an app that reads them slowly. No key
//! is given back by it (`lend`).

use std::thread::sleep;
use std::time::Duration;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::text::printable;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt as _, KEY_PRESS_EVENT, KEY_RELEASE_EVENT};

use crate::input::fake;
use crate::keysym::{self, NO_SYMBOL, NUM_LOCK, SHIFT_L};
use crate::lend::Lends;
use crate::person::{Kind, Posts};
use crate::watch::Watch;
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

    /// The key that gives `keysym` in the group `group` (0 or 1), and
    /// whether Shift is held for it: a key that gives it alone comes
    /// before one that gives it with Shift.
    pub(crate) fn key_for(&self, keysym: u32, group: usize) -> Option<(u8, bool)> {
        let on = |level: usize| {
            let gives = |names: &[u32]| keysym::levels(names, group)[level];
            let mut keys = self.keys();
            keys.find(|(_, names)| keysym::same(gives(names), keysym))
        };
        on(0)
            .map(|(code, _)| (code, false))
            .or_else(|| on(1).map(|(code, _)| (code, true)))
    }

    /// The spare keys: each key that lists no keysym, so that the layout
    /// gives nothing on it. The last is lent first.
    pub(crate) fn spares(&self) -> Vec<u8> {
        let empty = |names: &[u32]| names.iter().all(|name| *name == NO_SYMBOL);
        let spare = self.keys().filter(|(_, names)| empty(names));
        spare.map(|(code, _)| code).collect()
    }
}

/// How one character is typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stroke {
    /// A key of the layout, alone or with Shift held.
    Key { code: u8, shift: bool },
    /// A spare key, lent the keysym.
    Lent { keysym: u32 },
}

/// The stroke for `keysym` on `layout` with its group `group` active.
pub(crate) fn stroke(layout: &Layout, group: usize, keysym: u32) -> Stroke {
    layout
        .key_for(keysym, group)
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

/// The group of the layout that is active in `mask`, the first as 0: the
/// server's keyboard extension keeps it in bits 13 and 14, a latched
/// group counted in.
pub(crate) const fn group(mask: u16) -> usize {
    ((mask >> 13) & 3) as usize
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
    /// The spare keys of the layout, for a stroke that lends one, and
    /// how many keysyms a key lists.
    spares: Vec<u8>,
    per: usize,
}

impl Typing {
    /// Lays out `text` on the layout, the modifiers and the group as they
    /// are now. Nothing is posted.
    pub(crate) fn plan(desktop: &Desktop, lends: &mut Lends, text: &str) -> Result<Self, Error> {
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
                     or makes it a shortcut, so {}; let go of it or turn Caps Lock off, then \
                     type the rest",
                    held.join(", "),
                    untyped(text)
                ),
            ));
        }
        lends.keep(&layout);
        Self::lay_out(&layout, group(mask), text, lends.any())
    }

    /// The strokes of `text` on `layout` with its group `group` active:
    /// `unsupported` where that is its third or fourth group, and where a
    /// character needs Shift or a spare key that the layout has not.
    /// `relend` says that a key is lent already, which a stroke can be
    /// lent anew where no key is spare.
    pub(crate) fn lay_out(
        layout: &Layout,
        group: usize,
        text: &str,
        relend: bool,
    ) -> Result<Self, Error> {
        if group > 1 {
            return Err(Error::new(
                ErrorCode::Unsupported,
                format!(
                    "the keyboard is on layout {} of its layouts, and an X server says what a \
                     key gives on the first two only, so {}; switch to the first or the second \
                     layout, then type the rest",
                    group + 1,
                    untyped(text)
                ),
            ));
        }
        let (shift, spares) = (layout.key_for(SHIFT_L, group), layout.spares());
        let laid = |character: char| {
            let stroke = stroke(layout, group, keysym::of(character)?);
            let lacks = match (stroke, shift) {
                (Stroke::Key { shift: true, .. }, Some((_, true)) | None) => "no Shift key",
                (Stroke::Lent { .. }, _) if spares.is_empty() && !relend => {
                    "no key that gives it and no spare key to lend it to"
                }
                (Stroke::Key { .. } | Stroke::Lent { .. }, _) => return Ok(stroke),
            };
            Err(Error::new(
                ErrorCode::Unsupported,
                format!(
                    "the keyboard layout of this X server has {lacks} for the character `{}`, \
                     so {}",
                    printable(&character.to_string()),
                    untyped(text)
                ),
            ))
        };
        Ok(Self {
            strokes: text.chars().map(laid).collect::<Result<_, _>>()?,
            shift: shift.map(|(code, _)| code),
            spares,
            per: layout.per,
        })
    }

    /// The key presses the text makes, for the watch on the person's input.
    pub(crate) fn posts(&self) -> Posts {
        let shifted = |stroke: &&Stroke| matches!(stroke, Stroke::Key { shift: true, .. });
        let presses = self.strokes.len() + self.strokes.iter().filter(shifted).count();
        (Kind::Key, u64::try_from(presses).unwrap_or(u64::MAX))
    }

    /// Types the text, waiting `pause` after each character. A key it
    /// lends stays lent in `lends`. The first character that fails ends
    /// the text there. `watch` is the watch on the stop key, which is not
    /// to take a typed key for the person's.
    pub(crate) fn post(
        &self,
        desktop: &Desktop,
        lends: &mut Lends,
        watch: Option<&Watch>,
        pause: Duration,
    ) -> Result<(), Error> {
        self.strokes.iter().try_for_each(|stroke| {
            match (*stroke, self.shift) {
                (Stroke::Key { code, shift: false }, _) => {
                    lends.touch(code);
                    tap(desktop, watch, code)?;
                }
                (Stroke::Key { code, shift: true }, Some(shift)) => {
                    lends.touch(code);
                    let held = lends.hold(desktop, shift)?;
                    tap(desktop, watch, code)?;
                    held.now()?;
                }
                (Stroke::Lent { keysym }, _) => {
                    let code = lends.lend(desktop, &self.spares, self.per, keysym)?;
                    tap(desktop, watch, code)?;
                }
                (Stroke::Key { shift: true, .. }, None) => {
                    let why = "a character was laid out with Shift on a layout with no Shift key";
                    return Err(Error::new(ErrorCode::Unsupported, why));
                }
            }
            sleep(pause);
            Ok(())
        })
    }
}

/// What an error says was not typed: `text`, the text of one event. Core
/// sends a line one character to an event.
fn untyped(text: &str) -> String {
    format!(
        "offhand did not type `{}`; a type line is typed one character at a time, so what the \
         line has before that was typed, and nothing after it",
        printable(text)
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

/// A press of the key `code` and its release, which follows also where
/// the press failed: a release of a key that did not go down changes
/// nothing. The watch on the stop key does not look at the keyboard
/// meanwhile where the key is the one it watches (`Watch::own`).
fn tap(desktop: &Desktop, watch: Option<&Watch>, code: u8) -> Result<(), Error> {
    let _unseen = watch.and_then(|watch| watch.own(code));
    let up = Undo::new(move || fake(desktop, KEY_RELEASE_EVENT, code, 0, 0));
    fake(desktop, KEY_PRESS_EVENT, code, 0, 0)?;
    up.now()
}
