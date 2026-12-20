//! The spare keys that typed text borrows, and the keys it holds down.
//!
//! A spare key is a key code the layout lists no keysym for, so it gives
//! nothing. Nothing says no keyboard has a key with that code: the one
//! Xvfb leaves spare last, 248, is the code of the kernel's `KEY_UNKNOWN`.
//! A person who pressed such a key while it is lent would type the lent
//! character, and the watch on their input would count the press.
//!
//! A key stays lent after its press, because the app reads what a key
//! gives when it gets to the press, from the layout as it is then: a key
//! given back before that types nothing. So every lent key is given back
//! together (`give_back`), and only once the settle time
//! (`drive.type_settle_millis`) has passed since a lent key was last
//! pressed: an event that is not text gives them back where that time
//! has passed and is posted with them still lent where it has not, and
//! the start and the end of a batch and the end of the platform, a panic
//! included, wait what is left of it. A character lent already is typed
//! on its key again, and each other one takes another spare key: one that
//! was never lent while one is left, a key that was given back included,
//! so that an app still behind reads nothing for a press of that key and
//! not a later character. Once every spare key was lent, the one pressed
//! longest ago is lent anew, and an app that has not yet read that press
//! reads the new character in its place.
//!
//! A key that is lent, and each key while it is held down, is in this
//! process's mark on the root window (`mark`), written before the key
//! changes or goes down. The offhand that next starts a batch there, or
//! posts its first event, undoes what a process that is gone left
//! (`recover`).
//!
//! A `key` line presses whatever key gives its letter, a lent one where
//! the layout has no other. So its release goes to the key its press went
//! to (`post`), and a lent key is not given back while such a line holds
//! it down, except where a batch or the platform ends.

use std::cell::{Cell, OnceCell};
use std::collections::HashSet;
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{InputEvent, InputKey};
use x11rb::connection::Connection;
use x11rb::errors::ReplyError;
use x11rb::protocol::xproto::{Atom, ConnectionExt as _, KEY_PRESS_EVENT, KEY_RELEASE_EVENT};

use crate::input::{self, fake, keycode};
use crate::keysym::{self, NO_SYMBOL, RETURN, SHIFT_L, TAB};
use crate::mark;
use crate::typing::{Layout, Undo, untyped};
use crate::x11::{Desktop, lost};

/// The keys one platform has lent and holds down.
#[derive(Debug, Default)]
pub(crate) struct Lends {
    /// Each lent key and the keysym it lists, the one pressed longest ago
    /// first. A key that was given back stays, with no keysym.
    lent: Vec<(u8, u32)>,
    /// When a lent key was last pressed.
    pressed: Cell<Option<Instant>>,
    /// How long after that the lent keys stay lent.
    settle: Duration,
    /// The keys held down now, 0 for none: Shift, and the key of a
    /// character.
    down: Cell<[u8; 2]>,
    /// The atom of this process's mark, once it was asked for.
    mark: OnceCell<Atom>,
    /// The properties of the root window that are no offhand's mark.
    others: HashSet<Atom>,
    /// Whether what a killed offhand left was looked for.
    looked: bool,
    /// Each key a `key` line holds down, and the code its press went to.
    held: Vec<(InputKey, u8)>,
}

impl Lends {
    /// No key lent, and `settle` as the time a lent one stays lent after
    /// its last press: the setting `drive.type_settle_millis`.
    pub(crate) fn settling(settle: Duration) -> Self {
        let lends = Self::default();
        Self { settle, ..lends }
    }

    /// Sets the time a lent key stays lent after its last press.
    pub(crate) const fn settle(&mut self, settle: Duration) {
        self.settle = settle;
    }

    /// The keys `lent`, as if this platform had lent them and pressed one
    /// just now.
    #[cfg(test)]
    pub(crate) fn holding(lent: Vec<(u8, u32)>, settle: Duration) -> Self {
        let lends = Self::settling(settle);
        lends.pressed.set(Some(Instant::now()));
        Self { lent, ..lends }
    }

    /// Whether a key is lent now.
    pub(crate) fn any(&self) -> bool {
        self.lent.iter().any(|(_, keysym)| *keysym != NO_SYMBOL)
    }

    /// The key that is lent `keysym` now.
    fn has(&self, keysym: u32) -> Option<u8> {
        let found = self.lent.iter().find(|(_, lent)| *lent == keysym);
        found.map(|(code, _)| *code)
    }

    /// The key to lend next: the last of `spares` that was not lent
    /// yet, or where each was, the one pressed longest ago.
    pub(crate) fn next(&self, spares: &[u8]) -> Option<u8> {
        let lent = |code: &&u8| self.lent.iter().any(|(lent, _)| lent == *code);
        let free = spares.iter().rev().find(|code| !lent(code)).copied();
        free.or_else(|| self.lent.first().map(|(code, _)| *code))
    }

    /// The lent keys once `code` is lent `keysym` and pressed.
    pub(crate) fn with(&self, code: u8, keysym: u32) -> Vec<(u8, u32)> {
        let others = self.lent.iter().filter(|(lent, _)| *lent != code);
        others.copied().chain([(code, keysym)]).collect()
    }

    /// Notes a press of the key `code`: where it is lent, it is now the
    /// one pressed last.
    pub(crate) fn touch(&mut self, code: u8) {
        let lent = self.lent.iter().find(|(lent, _)| *lent == code);
        if let Some(keysym) = lent.map(|(_, keysym)| *keysym) {
            self.lent = self.with(code, keysym);
        }
    }

    /// Forgets each key that `layout` no longer lists as it was lent:
    /// another program changed it, and it is that program's now.
    pub(crate) fn keep(&mut self, layout: &Layout) {
        self.lent.retain(|lent| still(layout, *lent));
    }

    /// Writes this process's mark: the keys held down and the keys `lent`.
    fn write(&self, desktop: &Desktop, lent: &[(u8, u32)]) -> Result<(), Error> {
        let atom = match self.mark.get() {
            Some(atom) => *atom,
            None => {
                let atom = mark::atom(desktop, std::process::id())?;
                *self.mark.get_or_init(|| atom)
            }
        };
        mark::write(desktop, atom, self.down.get(), lent)
    }

    /// Lends a key the keysym `keysym` and gives its code: the key that
    /// lists it already, or else the next of `spares`, which list `per`
    /// keysyms each. The mark is written before the key changes.
    pub(crate) fn lend(
        &mut self,
        desktop: &Desktop,
        spares: &[u8],
        per: usize,
        keysym: u32,
    ) -> Result<u8, Error> {
        if let Some(code) = self.has(keysym) {
            self.touch(code);
            return Ok(code);
        }
        let code = self.next(spares).ok_or_else(no_spare)?;
        let lent = self.with(code, keysym);
        self.write(desktop, &lent)?;
        if let Err(failed) = remap(desktop, code, &keysym::lent(per, keysym)) {
            // The key is as it was, so the mark is again too.
            _ = self.write(desktop, &self.lent);
            let named = keysym::character(keysym).map(String::from);
            let named = named.unwrap_or_else(|| format!("{keysym:#x}"));
            let message = format!("{}, so {}", failed.message, untyped(&named));
            return Err(Error::new(failed.code, message));
        }
        self.lent = lent;
        Ok(code)
    }

    /// Says in the mark that the key `code` is down, or with 0 that none
    /// is, in `place`: 0 for Shift, 1 for the key of a character.
    fn down(&self, desktop: &Desktop, place: usize, code: u8) -> Result<(), Error> {
        let mut down = self.down.get();
        down[place] = code;
        self.down.set(down);
        self.write(desktop, &self.lent)
    }

    /// Presses the key `code` with the mark saying so first, and gives
    /// the guard that lets it go and then takes it out of the mark. A
    /// release of a key that did not go down changes nothing, so one is
    /// sent also where the press failed.
    pub(crate) fn press<'a>(
        &'a self,
        desktop: &'a Desktop,
        place: usize,
        code: u8,
    ) -> Result<Undo<impl FnMut() -> Result<(), Error> + 'a>, Error> {
        self.down(desktop, place, code)?;
        let up = Undo::new(move || {
            fake(desktop, KEY_RELEASE_EVENT, code, 0, 0)?;
            self.down(desktop, place, 0)
        });
        fake(desktop, KEY_PRESS_EVENT, code, 0, 0)?;
        Ok(up)
    }

    /// Holds the key `code`, Shift, until the guard it gives is dropped.
    pub(crate) fn hold<'a>(
        &'a self,
        desktop: &'a Desktop,
        code: u8,
    ) -> Result<Undo<impl FnMut() -> Result<(), Error> + 'a>, Error> {
        self.press(desktop, 0, code)
    }

    /// Presses the key `code` of a character and lets it go.
    pub(crate) fn tap(&self, desktop: &Desktop, code: u8) -> Result<(), Error> {
        let up = self.press(desktop, 1, code)?;
        if self.has_lent(code) {
            self.pressed.set(Some(Instant::now()));
        }
        up.now()
    }

    /// Posts an event that is not text. A `key` line's release goes to
    /// the key its press went to, whatever the layout gives by then: a
    /// release looked up anew finds no key, or another, once a lent key
    /// was given back or the person changed the layout, and the key that
    /// was pressed would stay down. A lent key such a line presses is in
    /// the mark while it is down, and its settle time starts anew.
    pub(crate) fn post(&mut self, desktop: &Desktop, event: &InputEvent) -> Result<(), Error> {
        match event {
            InputEvent::KeyDown(key) => {
                let code = keycode(desktop, *key)?;
                self.held.retain(|held| held.0 != *key);
                self.held.push((*key, code));
                if self.has_lent(code) {
                    self.down(desktop, 1, code)?;
                    self.pressed.set(Some(Instant::now()));
                }
                fake(desktop, KEY_PRESS_EVENT, code, 0, 0)
            }
            InputEvent::KeyUp(key) => {
                // A release of a key no press is known of: as the layout
                // names it now.
                let held = self.held.iter().find(|held| held.0 == *key);
                let Some(code) = held.map(|held| held.1) else {
                    return input::post(desktop, event);
                };
                fake(desktop, KEY_RELEASE_EVENT, code, 0, 0)?;
                self.held.retain(|held| held.0 != *key);
                if self.down.get()[1] == code {
                    self.down(desktop, 1, 0)?;
                }
                Ok(())
            }
            InputEvent::PointerMove { .. }
            | InputEvent::ButtonDown(_)
            | InputEvent::ButtonUp(_)
            | InputEvent::Wheel { .. }
            | InputEvent::Text(_) => input::post(desktop, event),
        }
    }

    /// Whether the key `code` is lent now.
    fn has_lent(&self, code: u8) -> bool {
        let lent = |(lent, keysym): &(u8, u32)| *lent == code && *keysym != NO_SYMBOL;
        self.lent.iter().any(lent)
    }

    /// How long the lent keys still stay lent: what is left of the settle
    /// time since one was last pressed. Nothing where none is lent.
    pub(crate) fn due(&self, now: Instant) -> Duration {
        let pressed = self.pressed.get().filter(|_| self.any());
        let since = pressed.map(|pressed| now.saturating_duration_since(pressed));
        since.map_or(Duration::ZERO, |since| self.settle.saturating_sub(since))
    }

    /// Gives every lent key its empty list back and takes them out of the
    /// mark, once the settle time has passed since one was last pressed:
    /// with `wait` it waits for what is left of that time, and without it
    /// gives nothing back where some is left, or where a `key` line holds
    /// a lent key down. The keys stay known as pressed when they were
    /// (`next`). Nothing waits where no key is lent.
    pub(crate) fn give_back(&mut self, desktop: &Desktop, wait: bool) -> Result<(), Error> {
        let due = self.due(Instant::now());
        let free = due.is_zero() && self.down.get()[1] == 0;
        if !self.any() || !(wait || free) {
            return Ok(());
        }
        sleep(due);
        let given = Layout::read(desktop).and_then(|layout| blank(desktop, &layout, &self.lent));
        self.lent.iter_mut().for_each(|lent| lent.1 = NO_SYMBOL);
        // The mark goes also where a key could not be given back: nothing
        // that reads it later could do more.
        self.write(desktop, &self.lent).and(given)
    }

    /// Undoes what each offhand that is gone left on this display: it
    /// lets go of the keys its mark says it held down, empties the keys
    /// the mark says it lent and that still list that, and takes the mark
    /// away, also where one of those failed. A mark whose process is
    /// still there is left: that offhand is typing now. Without `again`
    /// it looks only where this platform has not looked yet.
    ///
    /// A mark is no proof that an offhand wrote it, so a key is let go
    /// only where it is one a `type` line presses (`typed`): no mark has
    /// Ctrl, Alt or a key that gives no character let go.
    pub(crate) fn recover(&mut self, desktop: &Desktop, again: bool) -> Result<(), Error> {
        if self.looked && !again {
            return Ok(());
        }
        self.looked = true;
        let left = mark::left(desktop, &mut self.others)?;
        if left.is_empty() {
            return Ok(());
        }
        let setup = desktop.conn().setup();
        let keys = setup.min_keycode..=setup.max_keycode;
        let layout = Layout::read(desktop)?;
        let mut undone = Ok(());
        for (atom, values) in left {
            let (down, lent) = mark::said(&values, &keys);
            let mut up = down.iter().filter(|code| typed(&layout, **code));
            let up = up.try_for_each(|code| fake(desktop, KEY_RELEASE_EVENT, *code, 0, 0));
            let sent = desktop.conn().delete_property(desktop.root, atom);
            sent.map_err(lost)?.ignore_error();
            undone = undone.and(up).and(blank(desktop, &layout, &lent));
        }
        // The last mark is gone on the server also where no request follows.
        desktop.conn().flush().map_err(lost)?;
        undone
    }
}

/// Whether `layout` lists the key of `lent` as it was lent, or lists
/// nothing for one that was given back.
fn still(layout: &Layout, (code, keysym): (u8, u32)) -> bool {
    let empty = |names: &[u32]| names.iter().all(|name| *name == NO_SYMBOL);
    let names = layout.of(code);
    names.is_some_and(|names| match keysym {
        NO_SYMBOL => empty(names),
        keysym => keysym::is_lent(names, keysym),
    })
}

/// Whether a `type` line can press the key `code` of `layout`: one that
/// lists Shift, Return, Tab or a character.
fn typed(layout: &Layout, code: u8) -> bool {
    let pressed =
        |name: &u32| matches!(*name, SHIFT_L | RETURN | TAB) || keysym::character(*name).is_some();
    layout
        .of(code)
        .is_some_and(|names| names.iter().any(pressed))
}

/// Empties each key of `lent` that `layout`, the layout now, still lists
/// as it was lent. A key that lists anything else is another program's
/// now, or was never changed, and is left as it is.
fn blank(desktop: &Desktop, layout: &Layout, lent: &[(u8, u32)]) -> Result<(), Error> {
    let nothing = vec![NO_SYMBOL; layout.per];
    let ours = |lent: &&(u8, u32)| lent.1 != NO_SYMBOL && still(layout, **lent);
    let mut ours = lent.iter().filter(ours);
    ours.try_for_each(|(code, _)| remap(desktop, *code, &nothing))
}

fn no_spare() -> Error {
    Error::new(
        ErrorCode::Unsupported,
        "the keyboard layout of this X server has no spare key to lend a character to",
    )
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
