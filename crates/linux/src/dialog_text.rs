//! The words of a question as the dialog draws them: only characters the
//! person can read for what they are, in lines that fit the window.
//!
//! A core font of the X server draws one glyph for each character, in the
//! order of the text, and nothing more. So what it cannot draw honestly is
//! shown as an escape, `\u{...}`, never dropped and never blank: the person
//! can then see that the name on screen is not what it looks like. That is
//! every character the font has no glyph for, every control character, a
//! character that changes how text runs or shows nothing (the format
//! characters, among them the bidirectional overrides), and the scripts
//! written from right to left, which a font of this kind would draw in the
//! wrong order. A backslash is escaped too, so a `\` on screen always
//! begins an escape.

use std::ops::RangeInclusive;

/// Characters that are not drawn as themselves whatever the font has: they
/// show nothing, or they change how the text around them runs.
const FORMAT: [RangeInclusive<u32>; 7] = [
    0x00ad..=0x00ad,
    0x200b..=0x200f,
    0x202a..=0x202e,
    0x2060..=0x206f,
    0xfeff..=0xfeff,
    0xfff9..=0xfffb,
    0xe0000..=0xe007f,
];

/// The scripts written from right to left, and their presentation forms.
const RIGHT_TO_LEFT: [RangeInclusive<u32>; 3] = [0x0590..=0x08ff, 0xfb1d..=0xfdff, 0xfe70..=0xfefe];

/// The last character a core font addresses: two bytes.
const REACH: u32 = 0xffff;

/// Whether `ch` is drawn as itself, given whether the font has a glyph for
/// it.
fn plain(ch: char, covers: &dyn Fn(char) -> bool) -> bool {
    let code = u32::from(ch);
    code <= REACH
        && ch != '\\'
        && !ch.is_control()
        && !FORMAT.iter().any(|range| range.contains(&code))
        && !RIGHT_TO_LEFT.iter().any(|range| range.contains(&code))
        && covers(ch)
}

/// The code units to draw for `text`, a list for each line of it. A line
/// ends at `\n`; nothing else that is a control character reaches the
/// server.
pub(crate) fn units(text: &str, covers: &dyn Fn(char) -> bool) -> Vec<Vec<u16>> {
    text.split('\n')
        .map(|line| {
            let mut drawn = Vec::new();
            for ch in line.chars() {
                if plain(ch, covers) {
                    // `plain` holds ch to two bytes.
                    drawn.push(u16::try_from(u32::from(ch)).unwrap_or(0x20));
                } else {
                    drawn.extend(
                        ch.escape_unicode()
                            .map(|part| u16::try_from(u32::from(part)).unwrap_or(0x3f)),
                    );
                }
            }
            drawn
        })
        .collect()
}

/// `lines` cut so that none is wider than `most` by `width`, at the last
/// space that fits, or in the middle of a word that has none.
pub(crate) fn wrap(lines: Vec<Vec<u16>>, width: &dyn Fn(u16) -> i32, most: i32) -> Vec<Vec<u16>> {
    let mut wrapped = Vec::new();
    for line in lines {
        let mut rest = line.as_slice();
        loop {
            let (mut used, mut cut, mut space) = (0, rest.len(), None);
            for (at, unit) in rest.iter().enumerate() {
                used += width(*unit);
                // At least one unit goes on every line.
                if used > most && at > 0 {
                    cut = at;
                    break;
                }
                if *unit == 0x20 {
                    space = Some(at);
                }
            }
            if cut == rest.len() {
                wrapped.push(rest.to_vec());
                break;
            }
            // Break after the last space that fits, if there is one.
            let at = space.map_or(cut, |at| at + 1);
            wrapped.push(rest[..at].to_vec());
            rest = &rest[at..];
        }
    }
    wrapped
}
