//! The letters of a question that offhand draws itself.

use crate::dialog_arabic::{characters, ours, place, rows, unit, width};

/// The units of `text` in the order it is written, 0 for a character that
/// is not drawn here.
fn units(text: &str) -> Vec<u16> {
    let line = characters(text);
    let (mut units, mut at) = (Vec::new(), 0);
    while at < line.len() {
        let (unit, stands_for) = unit(&line, at, &units).unwrap_or((0, 1));
        units.push(unit);
        at += stands_for;
    }
    units
}

#[test]
fn a_letter_takes_the_form_that_joins_its_neighbours() {
    // Hah joins thal, and thal does not join feh.
    assert_eq!(units("حذف"), [0xfea3, 0xfeac, 0xfed1]);
    // One letter alone, at the start, in the middle and at the end.
    assert_eq!(units("ه ههه"), [0xfee9, 0, 0xfeeb, 0xfeec, 0xfeea]);
    // A hamza joins nothing, and nothing joins it.
    assert_eq!(units("بءب"), [0xfe8f, 0xfe80, 0xfe8f]);
    // The stroke that lengthens a word joins both ways.
    assert_eq!(units("بـب"), [0xfe91, 0x640, 0xfe90]);
    assert_eq!(units("چگ"), [0xfb7c, 0xfb93]);
}

#[test]
fn a_lam_and_its_alef_are_one_shape() {
    assert_eq!(units("لا"), [0xfefb]);
    assert_eq!(units("بلأ"), [0xfe91, 0xfef8]);
    assert_eq!(units("الإرسال").len(), 6);
    // With the mark written before the alef or after it.
    assert_eq!(units("لًا"), [0xfefb, 0x64b]);
    assert_eq!(units("لاً"), [0xfefb, 0x64b]);
    // With two, the second of which it has no place for.
    assert_eq!(units("بل\u{64e}\u{651}ا"), [0xfe91, 0xfefc, 0x64e, 0]);
}

#[test]
fn a_mark_shares_the_place_of_its_letter_or_is_not_drawn() {
    // "Permanently", in both of its spellings, and joined across the mark.
    let word = [0xfee7, 0xfeec, 0xfe8e, 0xfe8b];
    assert_eq!(
        units("نهائيًا"),
        [&word[..], &[0xfef4, 0x64b, 0xfe8e]].concat()
    );
    assert_eq!(
        units("نهائياً"),
        [&word[..], &[0xfef4, 0xfe8e, 0x64b]].concat()
    );
    assert_eq!((width(0x64b), width(0xfe8e)), (0, 10));
    // It moves aside for the ink of its letter.
    assert_eq!(
        (place(0xfe8e, &[0x64b]), place(0xfefb, &[0x64b])),
        (Some(0), Some(2))
    );
    // A second mark that no letter is written with, a mark on none, and one
    // the letter leaves no place.
    assert_eq!(units("بًً"), [0xfe8f, 0x64b, 0]);
    assert_eq!(units("ب\u{651}\u{64e}\u{64f}"), [0xfe8f, 0x651, 0x64e, 0]);
    assert_eq!(units("ً"), [0]);
    assert_eq!(units("1ً"), [0, 0]);
    assert_eq!(units("آً"), [0xfe81, 0]);
}

#[test]
fn letters_stay_joined_past_two_marks() {
    // "Registered", with its vowels, and the shadda first or second.
    let start = [0xfee3, 0x64f, 0xfeb4, 0x64e, 0xfea0];
    for (marks, both) in [
        ("\u{651}\u{64e}", [0x651, 0x64e]),
        ("\u{64e}\u{651}", [0x64e, 0x651]),
    ] {
        let word = units(&format!("م\u{64f}س\u{64e}ج{marks}ل"));
        assert_eq!(word, [&start[..], &both, &[0xfede]].concat());
    }
    // One that leaves the second no place parts nothing either.
    assert_eq!(units("ب\u{651}\u{64c}ب"), [0xfe91, 0x651, 0, 0xfe90]);
}

#[test]
fn whatever_is_drawn_here_has_ink_of_its_own() {
    let mut drawn = 0;
    for code in 0..=0x2_ffff {
        let Some(ch) = char::from_u32(code) else {
            continue;
        };
        for text in [
            format!("{ch}"),
            format!("ب{ch}"),
            format!("{ch}ب"),
            format!("ب{ch}ب"),
        ] {
            let line = characters(&text);
            let at = line.iter().position(|one| *one == ch).expect("it is there");
            let before: &[u16] = if at > 0 { &[0xfe91] } else { &[] };
            let Some((unit, _)) = unit(&line, at, before) else {
                continue;
            };
            assert!((0x600..0x700).contains(&code), "{ch:?} is no Arabic letter");
            assert!(ours(unit), "{unit:x}");
            let glyph = rows(unit).unwrap_or_else(|| panic!("no glyph for {unit:x}"));
            assert!(glyph.iter().any(|row| *row != 0), "{unit:x} is blank");
            // The glyph stays inside its own ten columns.
            assert!(glyph.iter().all(|row| row & 0x3f == 0), "{unit:x}");
            drawn += 1;
        }
    }
    assert!(drawn > 0);
}

#[test]
fn a_mark_is_seen_whole_on_every_letter_it_is_drawn_on() {
    let count = |rows: [u16; 20]| rows.map(u16::count_ones).iter().sum::<u32>();
    let mut placed = 0;
    for letter in 0xfb50..=0xfefc {
        for mark in 0x64b..=0x652 {
            let Some(right) = place(letter, &[mark]) else {
                continue;
            };
            let (mark, letter) = (rows(mark).expect("a mark"), rows(letter).expect("a letter"));
            // Ten columns, as the letter itself has.
            let row = |at: usize| (mark[at] >> right | letter[at]) & 0xffc0;
            let both = std::array::from_fn(row);
            assert_eq!(count(both), count(mark) + count(letter));
            placed += 1;
        }
    }
    assert!(placed > 0);
}
