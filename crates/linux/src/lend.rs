//! The spare keys that typed text borrows, and the mark that says so.
//!
//! A spare key is a key code the layout lists no keysym for, so it gives
//! nothing. Nothing says no keyboard has a key with that code: the one
//! Xvfb leaves spare last, 248, is the code of the kernel's `KEY_UNKNOWN`.
//! A person who pressed such a key while it is lent would type the lent
//! character, and the watch on their input would count the press.
//!
//! A key stays lent after its press, because the app reads what a key
//! gives when it gets to the press, from the layout as it is then: a key
//! given back before that types nothing. Every lent key is given back
//! together (`give_back`): before an event that is not text, when a batch
//! begins or ends and when the platform is dropped, a panic included. A
//! character lent already is typed on its key again, and each other one
//! takes another spare key: one that was never lent while one is left,
//! a key that was given back included, so that an app still behind reads
//! nothing for a press of that key and not a later character. Once every
//! spare key was lent, the one pressed longest ago is lent anew, and an
//! app that has not yet read that press reads the new character in its
//! place.
//!
//! A process that is killed gives nothing back, and one killed with
//! `KILL` cannot. So the root window carries a mark while a key is lent
//! or Shift is held: the id of the process, the key it holds and each lent
//! key with its keysym, written before the key changes. The offhand that
//! next posts input there gives back what a process that is gone left
//! (`recover`).

use std::path::Path;

use offhand_core::error::{Error, ErrorCode};
use x11rb::connection::Connection;
use x11rb::errors::ReplyError;
use x11rb::protocol::xproto::{
    AtomEnum, ConnectionExt as _, KEY_PRESS_EVENT, KEY_RELEASE_EVENT, PropMode,
};
use x11rb::wrapper::ConnectionExt as _;

use crate::input::fake;
use crate::keysym::{self, NO_SYMBOL};
use crate::typing::{Layout, Undo};
use crate::x11::{Desktop, lost};

/// The most 32-bit values of the mark that are read: more than a mark of
/// every key code holds.
const MARK_MOST: u32 = 1024;

/// The keys one platform has lent.
#[derive(Debug, Default)]
pub(crate) struct Lends {
    /// Each lent key and the keysym it lists, the one pressed longest ago
    /// first. A key that was given back stays, with no keysym.
    lent: Vec<(u8, u32)>,
    /// Whether what a killed offhand left was looked for.
    looked: bool,
}

impl Lends {
    /// The keys `lent`, as if this platform had lent them.
    #[cfg(test)]
    pub(crate) fn holding(lent: Vec<(u8, u32)>) -> Self {
        let looked = false;
        Self { lent, looked }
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
        mark(desktop, &lent, None)?;
        if let Err(failed) = remap(desktop, code, &keysym::lent(per, keysym)) {
            // The key is as it was, so the mark is again too.
            _ = mark(desktop, &self.lent, None);
            return Err(failed);
        }
        self.lent = lent;
        Ok(code)
    }

    /// Presses the key `code`, Shift, with the mark saying so first, and
    /// gives the guard that lets it go. A release of a key that did not
    /// go down changes nothing, so one is sent also where the press
    /// failed.
    pub(crate) fn hold<'a>(
        &'a self,
        desktop: &'a Desktop,
        code: u8,
    ) -> Result<Undo<impl FnMut() -> Result<(), Error> + 'a>, Error> {
        let up = Undo::new(move || {
            fake(desktop, KEY_RELEASE_EVENT, code, 0, 0)?;
            mark(desktop, &self.lent, None)
        });
        mark(desktop, &self.lent, Some(code))?;
        fake(desktop, KEY_PRESS_EVENT, code, 0, 0)?;
        Ok(up)
    }

    /// Gives every lent key its empty list back and takes the mark away.
    /// The keys stay known as pressed when they were (`next`).
    pub(crate) fn give_back(&mut self, desktop: &Desktop) -> Result<(), Error> {
        if !self.any() {
            return Ok(());
        }
        let given = blank(desktop, &self.lent);
        self.lent.iter_mut().for_each(|lent| lent.1 = NO_SYMBOL);
        // The mark goes also where a key could not be given back: nothing
        // that reads it later could do more.
        mark(desktop, &[], None).and(given)
    }

    /// Gives back what an offhand that was killed left on this display: it
    /// lets go of the key the mark says it held and empties the keys the
    /// mark says it lent. Done once for a platform, before its first
    /// event. A mark whose process is still there is left: that offhand is
    /// typing now.
    // shortcut: the mark of a killed process is left while `/proc` still
    // shows its id, until its parent has taken its exit or because a
    // later process has the id, and the next lend writes over it; add
    // the start time of the process to the mark if that is ever seen.
    pub(crate) fn recover(&mut self, desktop: &Desktop) -> Result<(), Error> {
        if self.looked {
            return Ok(());
        }
        let name = desktop.atoms._OFFHAND_LENT;
        let left = desktop.property(desktop.root, name, MARK_MOST)?;
        let said = left.as_ref().and_then(|left| left.value32());
        let said: Vec<u32> = said.map(Iterator::collect).unwrap_or_default();
        if let [process, held, lent @ ..] = &said[..]
            && !Path::new(&format!("/proc/{process}")).exists()
        {
            if let Some(code) = u8::try_from(*held).ok().filter(|code| *code != 0) {
                fake(desktop, KEY_RELEASE_EVENT, code, 0, 0)?;
            }
            let lent = lent.as_chunks::<2>().0.iter();
            let lent = lent.filter_map(|[code, name]| Some((u8::try_from(*code).ok()?, *name)));
            blank(desktop, &lent.collect::<Vec<_>>())?;
            mark(desktop, &[], None)?;
        }
        self.looked = true;
        Ok(())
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

/// Empties each key of `lent` that the layout still lists as it was lent.
/// A key that lists anything else is another program's now, or was never
/// changed, and is left as it is.
fn blank(desktop: &Desktop, lent: &[(u8, u32)]) -> Result<(), Error> {
    let layout = Layout::read(desktop)?;
    let nothing = vec![NO_SYMBOL; layout.per];
    let ours = |lent: &&(u8, u32)| lent.1 != NO_SYMBOL && still(&layout, **lent);
    let mut ours = lent.iter().filter(ours);
    ours.try_for_each(|(code, _)| remap(desktop, *code, &nothing))
}

/// Writes the mark on the root window: this process, the key it holds
/// down (0 for none) and each lent key with its keysym. With nothing held
/// and nothing lent the mark is taken away.
fn mark(desktop: &Desktop, lent: &[(u8, u32)], held: Option<u8>) -> Result<(), Error> {
    let (conn, name) = (desktop.conn(), desktop.atoms._OFFHAND_LENT);
    let lent = lent.iter().filter(|(_, keysym)| *keysym != NO_SYMBOL);
    let lent: Vec<u32> = lent
        .flat_map(|(code, keysym)| [(*code).into(), *keysym])
        .collect();
    if lent.is_empty() && held.is_none() {
        let sent = conn.delete_property(desktop.root, name);
        sent.map_err(lost)?.ignore_error();
    } else {
        let mut said = vec![std::process::id(), held.map_or(0, u32::from)];
        said.extend(lent);
        let (mode, kind) = (PropMode::REPLACE, AtomEnum::CARDINAL);
        let sent = conn.change_property32(mode, desktop.root, name, kind, &said);
        sent.map_err(lost)?.ignore_error();
    }
    // The server has the mark before the request that follows it, and
    // also where none follows.
    conn.flush().map_err(lost)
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
