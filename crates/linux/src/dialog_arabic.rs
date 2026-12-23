//! The Arabic of a question, drawn from letters offhand carries itself.
//!
//! An X server need not have a core font with Arabic, and one that has it
//! neither joins the letters nor turns their order. So the letters are in
//! `arabic_10x20.hex`, copied from a public-domain font (see `NOTICE`), and
//! a letter becomes the form that joins its neighbours here: the unit of a
//! form is its code among Unicode's Arabic presentation forms. Such a code
//! in the text itself is an escape (`dialog_text`), so a unit of `ours`
//! always comes from here. A character with no glyph in the file is no
//! unit of ours, and so an escape.

const FONT: &str = include_str!("arabic_10x20.hex");

/// The size of every glyph, and how much of it is above the base line.
pub(crate) const WIDTH: i32 = 10;
const ROWS: usize = 20;
pub(crate) const ASCENT: i32 = 16;
pub(crate) const DESCENT: i32 = 4;

/// Each letter, the first of its forms and how many it has. The forms
/// follow each other: alone, joined to the letter before, to the one
/// after, to both. A letter with two never joins the one after it, and a
/// letter with one joins none.
const LETTERS: [(char, u16, u16); 43] = [
    ('\u{621}', 0xfe80, 1), // hamza
    ('\u{622}', 0xfe81, 2), // alef with madda
    ('\u{623}', 0xfe83, 2), // alef with hamza above
    ('\u{624}', 0xfe85, 2), // waw with hamza
    ('\u{625}', 0xfe87, 2), // alef with hamza below
    ('\u{626}', 0xfe89, 4), // yeh with hamza
    ('\u{627}', 0xfe8d, 2), // alef
    ('\u{628}', 0xfe8f, 4), // beh
    ('\u{629}', 0xfe93, 2), // teh marbuta
    ('\u{62a}', 0xfe95, 4), // teh
    ('\u{62b}', 0xfe99, 4), // theh
    ('\u{62c}', 0xfe9d, 4), // jeem
    ('\u{62d}', 0xfea1, 4), // hah
    ('\u{62e}', 0xfea5, 4), // khah
    ('\u{62f}', 0xfea9, 2), // dal
    ('\u{630}', 0xfeab, 2), // thal
    ('\u{631}', 0xfead, 2), // reh
    ('\u{632}', 0xfeaf, 2), // zain
    ('\u{633}', 0xfeb1, 4), // seen
    ('\u{634}', 0xfeb5, 4), // sheen
    ('\u{635}', 0xfeb9, 4), // sad
    ('\u{636}', 0xfebd, 4), // dad
    ('\u{637}', 0xfec1, 4), // tah
    ('\u{638}', 0xfec5, 4), // zah
    ('\u{639}', 0xfec9, 4), // ain
    ('\u{63a}', 0xfecd, 4), // ghain
    ('\u{641}', 0xfed1, 4), // feh
    ('\u{642}', 0xfed5, 4), // qaf
    ('\u{643}', 0xfed9, 4), // kaf
    (LAM, 0xfedd, 4),
    ('\u{645}', 0xfee1, 4), // meem
    ('\u{646}', 0xfee5, 4), // noon
    ('\u{647}', 0xfee9, 4), // heh
    ('\u{648}', 0xfeed, 2), // waw
    ('\u{649}', 0xfeef, 2), // alef maksura
    ('\u{64a}', 0xfef1, 4), // yeh
    ('\u{67e}', 0xfb56, 4), // peh
    ('\u{686}', 0xfb7a, 4), // tcheh
    ('\u{698}', 0xfb8a, 2), // jeh
    ('\u{6a4}', 0xfb6a, 4), // veh
    ('\u{6a9}', 0xfb8e, 4), // keheh
    ('\u{6af}', 0xfb92, 4), // gaf
    ('\u{6cc}', 0xfbfc, 4), // farsi yeh
];

const LAM: char = '\u{644}';
/// The alefs that make one shape with a lam before them, and the first of
/// its two forms: alone, and joined to the letter before.
const AFTER_LAM: [(char, u16); 4] = [
    ('\u{622}', 0xfef5),
    ('\u{623}', 0xfef7),
    ('\u{625}', 0xfef9),
    ('\u{627}', 0xfefb),
];

/// The sign that doubles a letter, the one that another may stand with.
const SHADDA: u16 = 0x651;

/// The stroke that lengthens a word: it joins on both sides.
const TATWEEL: char = '\u{640}';

/// The vowel signs and the like, which go over or under the letter before.
fn is_mark(code: u16) -> bool {
    (0x64b..=0x652).contains(&code)
}

/// Whether `unit` is drawn from `FONT` and not in the server's font.
pub(crate) fn ours(unit: u16) -> bool {
    matches!(unit, 0x600..=0x6ff | 0xfb50..=0xfbff | 0xfe80..=0xfefc)
}

/// How far the pen moves after `unit`, one of `ours`. A mark comes before
/// its letter in the order things are drawn, and shares its place.
pub(crate) fn width(unit: u16) -> i32 {
    if is_mark(unit) { 0 } else { WIDTH }
}

/// The glyph of `unit`, its rows from the top with the leftmost pixel in
/// the highest bit.
pub(crate) fn rows(unit: u16) -> Option<[u16; ROWS]> {
    let code = format!("{unit:04X}:");
    let digits = FONT.lines().find_map(|line| line.strip_prefix(&code))?;
    let mut rows = [0; ROWS];
    for (at, row) in rows.iter_mut().enumerate() {
        *row = u16::from_str_radix(digits.get(4 * at..4 * at + 4)?, 16).ok()?;
    }
    Some(rows)
}

/// How many pixels to the right the last of `marks` is drawn on `letter`,
/// which carries the others already, so that no ink meets and none leaves
/// the glyph's own columns. None where there is no such place, no letter,
/// or more on it than one sign, or a shadda and one other.
pub(crate) fn place(letter: u16, marks: &[u16]) -> Option<i32> {
    let written = match marks {
        [_] => true,
        [one, other] => (*one == SHADDA) != (*other == SHADDA),
        _ => false,
    };
    if letter < 0xfb50 || !written {
        return None;
    }
    let (mut ink, mut last) = (rows(letter)?, None);
    for mark in marks {
        let mark = rows(*mark)?;
        let outside = u16::MAX >> WIDTH;
        let right = (0..WIDTH).find(|right| {
            let mut both = mark.iter().zip(&ink);
            both.all(|(mark, ink)| (mark >> right) & (ink | outside) == 0)
        })?;
        for (ink, mark) in ink.iter_mut().zip(mark) {
            *ink |= mark >> right;
        }
        last = Some(right);
    }
    last
}

/// The characters of `line`. The marks between a lam and its alef go behind
/// the alef, since the two are one shape and carry them together.
pub(crate) fn characters(line: &str) -> Vec<char> {
    let mut all: Vec<char> = line.chars().collect();
    for after in 1..all.len() {
        if all[after - 1] != LAM {
            continue;
        }
        let mark = |ch: &&char| code(**ch).is_some_and(is_mark);
        let alef = after + all[after..].iter().take_while(mark).count();
        if all.get(alef).is_some_and(|ch| with_lam(*ch).is_some()) {
            all[after..=alef].rotate_right(1);
        }
    }
    all
}

/// The unit to draw for the character of `line` at `at`, after the units
/// `drawn` so far, and how many characters it stands for. None for a character
/// that is not drawn here: it is no Arabic, or it is a mark that would not
/// be seen whole, because it follows no letter or the letter leaves it no
/// place.
pub(crate) fn unit(line: &[char], at: usize, drawn: &[u16]) -> Option<(u16, usize)> {
    let (ch, code) = (line[at], code(line[at])?);
    if is_mark(code) {
        let letter = drawn.iter().rposition(|unit| !is_mark(*unit))?;
        let marks = [&drawn[letter + 1..], &[code]].concat();
        return place(drawn[letter], &marks).map(|_| (code, 1));
    }
    let Some((first, count)) = forms(ch) else {
        let sign = (0x600..=0x6ff).contains(&code) && rows(code).is_some();
        return sign.then_some((code, 1));
    };
    let before = joining(line[..at].iter().rev()) == 4;
    if ch == LAM
        && let Some(shape) = line.get(at + 1).and_then(|next| with_lam(*next))
    {
        return Some((shape + u16::from(before), 2));
    }
    let after = count == 4 && joining(line[at + 1..].iter()) >= 2;
    let form = u16::from(before && count >= 2) + 2 * u16::from(after);
    Some((first + form, 1))
}

fn code(ch: char) -> Option<u16> {
    u16::try_from(u32::from(ch)).ok()
}

fn forms(ch: char) -> Option<(u16, u16)> {
    let found = LETTERS.iter().find(|(letter, ..)| *letter == ch)?;
    Some((found.1, found.2))
}

fn with_lam(alef: char) -> Option<u16> {
    let found = AFTER_LAM.iter().find(|(letter, _)| *letter == alef)?;
    Some(found.1)
}

/// How many forms the first letter of `beside` has, past its marks: 4 joins
/// on both sides, 2 only the letter before it. 0 where no letter is there.
fn joining<'a>(beside: impl Iterator<Item = &'a char>) -> u16 {
    let mut beside = beside.copied().peekable();
    while beside
        .next_if(|ch| code(*ch).is_some_and(is_mark))
        .is_some()
    {}
    match beside.next() {
        Some(TATWEEL) => 4,
        Some(ch) => forms(ch).map_or(0, |(_, count)| count),
        None => 0,
    }
}
