//! The mark an offhand keeps on the root window while it holds a key down
//! or has lent one, so that a later offhand can undo what a killed one
//! left: a process that is killed gives nothing back, and one killed with
//! `KILL` cannot.
//!
//! Each process writes a property of its own, `_OFFHAND_LENT_<its id>`,
//! so two that type on one display never write over each other. Its value
//! is numbers of 32 bits: the two keys the process holds down, Shift and
//! then the key of a character (0 for none), then each lent key and its
//! keysym. It is written before a key goes down or changes, and taken
//! away once nothing is held or lent. One process has one platform that
//! types.
//!
//! A property is no proof: any program on the display can write one. So
//! what is read from a mark is held to what an offhand writes (`said`),
//! and a lent key is emptied only while it still lists what the mark
//! says (`lend`).

use std::collections::HashSet;
use std::ops::RangeInclusive;
use std::path::Path;

use offhand_core::error::Error;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt as _, PropMode};
use x11rb::wrapper::ConnectionExt as _;

use crate::keysym;
use crate::x11::{Desktop, lost};

/// What every mark's name begins with.
const NAME: &str = "_OFFHAND_LENT_";

/// The most 32-bit values of a mark that are read: more than a mark of
/// every key code holds.
const MOST: u32 = 1024;

/// The name of the mark of the process `process`.
pub(crate) fn name(process: u32) -> String {
    format!("{NAME}{process}")
}

/// The process whose mark has the name `name`. None for any other name.
pub(crate) fn process(name: &str) -> Option<u32> {
    let id = name.strip_prefix(NAME)?;
    let digits = !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit());
    digits.then(|| id.parse().ok()).flatten()
}

/// The atom of the mark of the process `process`.
// shortcut: an X server keeps an atom until it restarts, so each offhand
// process that types leaves one name there. Keep every process's entry in
// one property, changed with the server grabbed, if a display ever runs
// short of atoms.
pub(crate) fn atom(desktop: &Desktop, process: u32) -> Result<Atom, Error> {
    let asked = desktop.conn().intern_atom(false, name(process).as_bytes());
    Ok(asked.map_err(lost)?.reply().map_err(lost)?.atom)
}

/// Writes this process's mark `atom`: the keys `down` and the keys `lent`
/// that list a keysym. With none of either the mark is taken away.
pub(crate) fn write(
    desktop: &Desktop,
    atom: Atom,
    down: [u8; 2],
    lent: &[(u8, u32)],
) -> Result<(), Error> {
    let conn = desktop.conn();
    let lent = lent
        .iter()
        .filter(|(_, keysym)| *keysym != keysym::NO_SYMBOL);
    let lent: Vec<u32> = lent
        .flat_map(|(code, keysym)| [(*code).into(), *keysym])
        .collect();
    if lent.is_empty() && down == [0; 2] {
        let sent = conn.delete_property(desktop.root, atom);
        sent.map_err(lost)?.ignore_error();
    } else {
        let mut said: Vec<u32> = down.map(u32::from).to_vec();
        said.extend(lent);
        let (mode, kind) = (PropMode::REPLACE, AtomEnum::CARDINAL);
        let sent = conn.change_property32(mode, desktop.root, atom, kind, &said);
        sent.map_err(lost)?.ignore_error();
    }
    // The server has the mark before the request that follows it, and
    // also where none follows.
    conn.flush().map_err(lost)
}

/// What a mark of the numbers `values` says its process held down and
/// lent, on a keyboard whose keys have the codes `keys`. Only what an
/// offhand writes is taken from it: a key of the keyboard, and as lent
/// only a keysym that names a character, which is all a `type` line
/// lends. So no mark has a key that gives Backspace or a key of the
/// number pad emptied.
pub(crate) fn said(values: &[u32], keys: &RangeInclusive<u8>) -> (Vec<u8>, Vec<(u8, u32)>) {
    let key = |code: &u32| u8::try_from(*code).ok().filter(|code| keys.contains(code));
    let (down, lent) = values.split_at(values.len().min(2));
    let lent = lent.as_chunks::<2>().0.iter();
    let lent = lent.filter(|[_, name]| keysym::character(*name).is_some());
    let lent = lent.filter_map(|[code, name]| Some((key(code)?, *name)));
    (down.iter().filter_map(key).collect(), lent.collect())
}

/// The marks that processes which are gone left on the root window: the
/// atom and the numbers of each. `others` keeps the names that are no
/// mark, which need not be asked about again.
// shortcut: a process counts as gone when `/proc` has no folder of its
// id, or one that says it has exited (`alive`). One whose id a later
// process has keeps its mark; add the start time of the process to the
// mark if that is ever seen.
pub(crate) fn left(
    desktop: &Desktop,
    others: &mut HashSet<Atom>,
) -> Result<Vec<(Atom, Vec<u32>)>, Error> {
    let conn = desktop.conn();
    let listed = conn.list_properties(desktop.root).map_err(lost)?;
    let listed = listed.reply().map_err(lost)?.atoms;
    let new = listed.into_iter().filter(|atom| !others.contains(atom));
    let new: Vec<Atom> = new.collect();
    // All asked first and then read: one wait for the server.
    let asked = new.iter().map(|atom| conn.get_atom_name(*atom));
    let asked = asked.collect::<Result<Vec<_>, _>>().map_err(lost)?;
    let mut left = Vec::new();
    for (atom, asked) in new.into_iter().zip(asked) {
        let name = asked.reply().map_err(lost)?.name;
        match std::str::from_utf8(&name).ok().and_then(process) {
            None => _ = others.insert(atom),
            Some(process) if process == std::process::id() || alive(process) => {}
            Some(_) => {
                let read = desktop.property(desktop.root, atom, MOST)?;
                let values = read.as_ref().and_then(|read| read.value32());
                left.push((atom, values.map(Iterator::collect).unwrap_or_default()));
            }
        }
    }
    Ok(left)
}

/// Whether a process has the id `process` now and still runs. One that
/// was killed keeps its folder in `/proc` until its parent takes its
/// exit, and gives nothing back meanwhile. A folder whose `stat` cannot
/// be read is of a process that runs.
pub(crate) fn alive(process: u32) -> bool {
    let folder = format!("/proc/{process}");
    let stat = std::fs::read_to_string(format!("{folder}/stat"));
    Path::new(&folder).exists() && !stat.is_ok_and(|stat| exited(&stat))
}

/// Whether `stat`, what `/proc` says of a process, is of one that has
/// exited: its state, the letter after the name in brackets, is `Z` or
/// `X`. The name may hold brackets and spaces itself.
pub(crate) fn exited(stat: &str) -> bool {
    let state = stat.rsplit_once(')').map(|(_, after)| after.trim_start());
    state.is_some_and(|state| state.starts_with(['Z', 'X']))
}
