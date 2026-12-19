//! The keysym, the X server's name for what a key gives, of a character
//! a `type` line types, and the two a key gives in the first or the
//! second group of the keyboard's layout. Nothing here asks the server.
//!
//! A character in Latin-1 is named by its own code; any other by its code
//! plus `0x0100_0000`, as the X11 protocol's appendix on keysyms has it.
//! An older keysym of a character outside Latin-1, as Greek and Arabic
//! layouts list theirs (`λ` as `0x7eb`), is not read back as that
//! character: such a key is not found, and the character goes through a
//! spare key (`typing`) instead.

use offhand_core::error::{Error, ErrorCode};

/// No keysym: a level, or a key, that gives nothing.
pub(crate) const NO_SYMBOL: u32 = 0;
/// The key that ends a line.
pub(crate) const RETURN: u32 = 0xff0d;
pub(crate) const TAB: u32 = 0xff09;
pub(crate) const SHIFT_L: u32 = 0xffe1;
pub(crate) const NUM_LOCK: u32 = 0xff7f;
/// The first keysym that names a character by its code.
const UNICODE: u32 = 0x0100_0000;

/// The keysym that types `character`. A line break, however it is
/// spelled, is Return, the key that makes one, and a tab is Tab, as on
/// Windows.
///
/// `unsupported` for any other control character: an app may read one as
/// a key or a shortcut, and those are a `key` line's to press.
pub(crate) fn of(character: char) -> Result<u32, Error> {
    match character {
        '\n' | '\r' => Ok(RETURN),
        '\t' => Ok(TAB),
        other if other.is_control() => Err(Error::new(
            ErrorCode::Unsupported,
            format!(
                "a type line cannot send the control character {}; press its key with a key line",
                offhand_core::text::escape(other)
            ),
        )),
        other => Ok(named(other)),
    }
}

/// The keysym that names a character that is not a control character.
fn named(character: char) -> u32 {
    let code = u32::from(character);
    if latin1(code) { code } else { UNICODE + code }
}

/// A code that names a printable character of Latin-1 as a keysym.
const fn latin1(code: u32) -> bool {
    matches!(code, 0x20..=0x7e | 0xa0..=0xff)
}

/// The character `keysym` names, when it names one by its code.
pub(crate) fn character(keysym: u32) -> Option<char> {
    if latin1(keysym) {
        return char::from_u32(keysym);
    }
    let code = keysym.checked_sub(UNICODE)?;
    // Below 0x100 a Unicode keysym would name Latin-1 or a control
    // character, which the protocol names otherwise.
    (code >= 0x100).then(|| char::from_u32(code)).flatten()
}

/// Whether two keysyms give the same: equal, or naming the same character.
pub(crate) fn same(one: u32, other: u32) -> bool {
    one == other || character(one).is_some_and(|c| character(other) == Some(c))
}

/// Whether `character` reads otherwise in upper case, so that Caps Lock
/// changes it.
pub(crate) fn cased(character: char) -> bool {
    one(character.to_lowercase()) != one(character.to_uppercase())
}

/// The keysyms of the first two levels of a key that lists `names`, in
/// the group `group` of the layout, its first (0) or its second (1):
/// level 1 with nothing held, level 2 with Shift. The core protocol lists
/// the first group's two, then the second group's two, and reads a key
/// that lists nothing for the second group as its first there too. Within
/// a group it reads one keysym `K`, or `K` and nothing, as lower and upper
/// case of `K` where `K` has case, and as `K` twice where it has none.
pub(crate) fn levels(names: &[u32], group: usize) -> [u32; 2] {
    let at = |place: usize| names.get(place).copied().unwrap_or(NO_SYMBOL);
    let second_group = group == 1 && [at(2), at(3)] != [NO_SYMBOL; 2];
    let from = if second_group { 2 } else { 0 };
    let (first, second) = (at(from), at(from + 1));
    if second != NO_SYMBOL {
        return [first, second];
    }
    let pair = character(first).and_then(|c| {
        let lower = one(c.to_lowercase())?;
        let upper = one(c.to_uppercase())?;
        (lower != upper).then(|| [named(lower), named(upper)])
    });
    pair.unwrap_or([first, first])
}

/// The one character of a change of case, or None where it gives more
/// (`ß` in upper case is `SS`).
fn one(mut characters: impl Iterator<Item = char>) -> Option<char> {
    let first = characters.next()?;
    characters.next().is_none().then_some(first)
}

/// The keysyms a spare key lists while it is lent for `keysym`: the
/// keysym on both levels, so that a Shift held cannot change it, and
/// nothing on the rest of the `per` a key lists. Such a key has one group,
/// so it gives the keysym whichever group is active.
pub(crate) fn lent(per: usize, keysym: u32) -> Vec<u32> {
    (0..per)
        .map(|level| if level < 2 { keysym } else { NO_SYMBOL })
        .collect()
}

/// Whether a key that lists `names` is still as it was lent for `keysym`:
/// the keysym on both levels, and after them nothing but the keysym
/// again, as the server lists the one group of a key for its second too.
pub(crate) fn is_lent(names: &[u32], keysym: u32) -> bool {
    let levels = names.iter().take(2).all(|name| *name == keysym);
    let rest = |name: &u32| *name == keysym || *name == NO_SYMBOL;
    keysym != NO_SYMBOL && !names.is_empty() && levels && names.iter().all(rest)
}
