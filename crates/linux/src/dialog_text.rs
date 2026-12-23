//! The words of a question as the dialog draws them: only characters the
//! person can read for what they are, in lines that fit the window.
//!
//! A core font of the X server draws one glyph for each character, in the
//! order of the text, and nothing more. Arabic is drawn from letters of our
//! own (`dialog_arabic`), in the order it is read in (`dialog_order`). What
//! cannot be drawn honestly is shown as an escape, `\u{...}`, never dropped
//! and never blank: the person can then see that the name on screen is not
//! what it looks like. That is every character the font has no glyph for,
//! every control character, a character that changes how text runs or shows
//! nothing (the format characters, among them the bidirectional overrides),
//! and the other scripts written from right to left. What is drawn as itself
//! is Arabic with a glyph of ours and what `plain` names, and the rest is
//! escaped: a mark, a space or a symbol outside Latin-1 is shown as its
//! escape even where the font has a glyph, because it may draw blank or on
//! top of its neighbour. The escapes the core wrote, `\"` and `\\` among them,
//! are drawn as they are, and a backslash that begins none is escaped, so a
//! `\` on screen always begins an escape.

use std::ops::RangeInclusive;

use crate::dialog_arabic::{characters, unit};
use crate::dialog_order::{drawn, escape, pieces};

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
/// The Arabic that `dialog_arabic` draws is taken out before `plain` is asked.
const RIGHT_TO_LEFT: [RangeInclusive<u32>; 3] = [0x0590..=0x08ff, 0xfb1d..=0xfdff, 0xfe70..=0xfefe];

/// The last character a core font addresses: two bytes.
const REACH: u32 = 0xffff;

/// Letters that draw as blanks.
const BLANK_LETTERS: [char; 5] = ['\u{115f}', '\u{1160}', '\u{3164}', '\u{ffa0}', '\u{345}'];

/// Whether `ch` is drawn as itself, given whether the font has a glyph for
/// it. The rule names what is drawn: the ASCII graphic characters and the
/// space, the Latin-1 characters from U+00A1 to U+00FF but the soft hyphen,
/// and beyond that only a letter or a digit (`char::is_alphanumeric`) that
/// is not one of `BLANK_LETTERS`. Every other character is an escape: the
/// marks that draw over their neighbour, the spaces and symbols that draw
/// blank or as something else, the controls, the format characters and the
/// right-to-left scripts, whatever the font has.
fn plain(ch: char, covers: &dyn Fn(char) -> bool) -> bool {
    let code = u32::from(ch);
    let named = match code {
        0x20..=0x7e => true,
        0xa1..=0xff => code != 0xad,
        _ => ch.is_alphanumeric() && !BLANK_LETTERS.contains(&ch),
    };
    named
        && code <= REACH
        && ch != '\\'
        && !ch.is_control()
        && !FORMAT.iter().any(|range| range.contains(&code))
        && !RIGHT_TO_LEFT.iter().any(|range| range.contains(&code))
        && covers(ch)
}

/// The code units to draw for `text`, a list for each line of it. A line
/// ends at `\n`; nothing else that is a control character reaches the
/// server. They are in the order of the text, which `wrap` turns into the
/// order they are drawn in.
pub(crate) fn units(text: &str, covers: &dyn Fn(char) -> bool) -> Vec<Vec<u16>> {
    text.split('\n')
        .map(|line| {
            let line = characters(line);
            let (mut drawn, mut at) = (Vec::new(), 0);
            while let Some(&ch) = line.get(at) {
                if let Some((unit, stands_for)) = unit(&line, at, &drawn) {
                    drawn.push(unit);
                    at += stands_for;
                    continue;
                }
                let escaped = escape(&line[at..]);
                if escaped > 0 {
                    let own = line[at..at + escaped].iter();
                    drawn.extend(own.map(|part| u16::try_from(u32::from(*part)).unwrap_or(0x3f)));
                    at += escaped;
                    continue;
                }
                at += 1;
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
/// space that fits, or in the middle of a word that has none but never of an
/// escape, and each in the order it is drawn in from left to right.
pub(crate) fn wrap(lines: Vec<Vec<u16>>, width: &dyn Fn(u16) -> i32, most: i32) -> Vec<Vec<u16>> {
    let mut wrapped = Vec::new();
    for line in lines {
        let pieces = pieces(&line);
        let mut rest = pieces.as_slice();
        loop {
            let (mut used, mut cut, mut space) = (0, rest.len(), None);
            for (at, (units, _)) in rest.iter().enumerate() {
                used += units.iter().map(|unit| width(*unit)).sum::<i32>();
                // At least one piece goes on every line.
                if used > most && at > 0 {
                    cut = at;
                    break;
                }
                if *units == [0x20] {
                    space = Some(at);
                }
            }
            if cut == rest.len() {
                wrapped.push(drawn(rest));
                break;
            }
            // Break after the last space that fits, if there is one.
            let at = space.map_or(cut, |at| at + 1);
            wrapped.push(drawn(&rest[..at]));
            rest = &rest[at..];
        }
    }
    wrapped
}
