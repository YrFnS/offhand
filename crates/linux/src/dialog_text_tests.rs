//! What the dialog does with the words of a question.

use crate::dialog_text::{units, wrap};

fn shown(line: &[u16]) -> String {
    line.iter()
        .filter_map(|u| char::from_u32((*u).into()))
        .collect()
}

fn latin(ch: char) -> bool {
    u32::from(ch) < 0x250
}

#[test]
fn what_the_font_lacks_is_shown_as_an_escape() {
    // Hebrew (a script run the other way), an emoji (beyond two bytes),
    // a right-to-left override, and a letter the font has.
    let lines = units("a\u{5d0}\u{1F600}\u{202E}z \u{e9}", &latin);
    assert_eq!(shown(&lines[0]), "a\\u{5d0}\\u{1f600}\\u{202e}z \u{e9}");
}

#[test]
fn arabic_is_drawn_joined_and_from_the_right() {
    // With a font that has no letter of it.
    let lines = wrap(units("button \"حذف\"", &latin), &|_| 1, 80);
    assert_eq!(shown(&lines[0]), "button \"\u{fed1}\u{feac}\u{fea3}\"");
}

#[test]
fn a_quoted_word_inside_a_name_stays_in_its_place() {
    // "Delete 'no' keep", as the core writes it.
    let lines = wrap(units(r#"button "احذف \"لا\" تحفظ""#, &latin), &|_| 1, 80);
    let (delete, keep) = (
        "\u{fed1}\u{feac}\u{fea3}\u{fe8d}",
        "\u{fec6}\u{fed4}\u{fea4}\u{fe97}",
    );
    assert_eq!(
        shown(&lines[0]),
        format!(r#"button "{keep} \"{}\" {delete}""#, "\u{fefb}")
    );
}

#[test]
fn an_escape_of_the_core_is_drawn_as_it_is() {
    let same = |text: &str| assert_eq!(shown(&units(text, &latin)[0]), text);
    same(r#"button "C:\\new \"x\" \n\r\t \u{202e}\u{10ffff}""#);
    // One that is cut short, or is none, has its backslash escaped.
    for (text, drawn) in [
        ("a\\", r"a\u{5c}"),
        (r"\u{20", r"\u{5c}u{20"),
        (r"\u{}", r"\u{5c}u{}"),
        (r"\u{1234567}", r"\u{5c}u{1234567}"),
        (r"\\\u{5d0}", r"\\\u{5d0}"),
    ] {
        assert_eq!(shown(&units(text, &latin)[0]), drawn, "{text}");
    }
}

#[test]
fn what_hides_or_reorders_among_arabic_letters_is_an_escape() {
    // The overrides, embeddings, isolates and marks of direction, what
    // joins or parts letters unseen, the presentation forms, a ligature, a
    // sign that goes round a number, letters with no glyph of ours, and
    // Hebrew, with a font that covers everything.
    let unseen = [0x61c, 0x200b, 0x200c, 0x200d, 0x200e, 0x200f, 0xfeff, 0xad];
    let turning = (0x202a..=0x202e).chain(0x2066..=0x2069);
    let others = [
        0xfe8d, 0xfe91, 0xfb56, 0xfdf2, 0x600, 0x6dd, 0x670, 0x6d5, 0x5d0,
    ];
    for code in unseen.into_iter().chain(turning).chain(others) {
        let ch = char::from_u32(code).expect("a character");
        let lines = wrap(units(&format!("\"ب{ch}ب\" x"), &|_| true), &|_| 1, 80);
        assert_eq!(
            shown(&lines[0]),
            format!("\"\u{fe8f}\\u{{{code:x}}}\u{fe8f}\" x"),
        );
    }
}

#[test]
fn a_font_that_has_no_glyph_gets_an_escape_and_not_a_blank() {
    let lines = units("n\u{e9}", &|ch| ch.is_ascii());
    assert_eq!(shown(&lines[0]), "n\\u{e9}");
}

#[test]
fn no_control_character_is_sent_and_a_backslash_is_an_escape() {
    let lines = units("a\tb\u{0}c\u{7f}d\u{85}e\rf\\g", &|_| true);
    assert_eq!(lines.len(), 1);
    let sent = &lines[0];
    assert!(sent.iter().all(|u| (0x20..0x7f).contains(u)), "{sent:?}");
    assert_eq!(
        shown(sent),
        "a\\u{9}b\\u{0}c\\u{7f}d\\u{85}e\\u{d}f\\u{5c}g"
    );
}

#[test]
fn a_new_line_starts_a_line() {
    let lines = units("one\n\ntwo", &|_| true);
    assert_eq!(
        lines.iter().map(|l| shown(l)).collect::<Vec<_>>(),
        ["one", "", "two"]
    );
}

#[test]
fn lines_are_cut_at_a_space_or_inside_a_word() {
    let cells = |text: &str| wrap(units(text, &|_| true), &|_| 1, 8);
    let words = |text: &str| cells(text).iter().map(|l| shown(l)).collect::<Vec<_>>();
    assert_eq!(words("aaa bbb ccc ddd"), ["aaa bbb ", "ccc ddd"]);
    assert_eq!(words("abcdefghijkl"), ["abcdefgh", "ijkl"]);
    assert_eq!(words(""), [""]);
    // A character wider than the window still goes on a line of its own.
    let wide = wrap(units("ab", &|_| true), &|_| 100, 8);
    assert_eq!(wide.len(), 2);
}

#[test]
fn only_what_is_named_is_drawn_as_itself() {
    // Marks, spaces and symbols that draw blank or over a neighbour, with a
    // font that covers everything.
    for ch in [
        '\u{301}', '\u{338}', '\u{a0}', '\u{2028}', '\u{2029}', '\u{3000}', '\u{2000}', '\u{200a}',
        '\u{3164}', '\u{2800}', '\u{115f}', '\u{fe0f}', '\u{180e}', '\u{34f}', '\u{345}',
        '\u{1160}', '\u{ffa0}', '\u{ad}', '\u{20ac}',
    ] {
        let drawn = units(&format!("a{ch}b"), &|_| true);
        let text = shown(&drawn[0]);
        assert!(
            text.starts_with("a\\u{") && text.ends_with("}b"),
            "{ch:?} drawn as {text}"
        );
    }
    for ch in [
        '\u{e9}', '\u{df}', '\u{3bb}', '\u{416}', '\u{4e2d}', '\u{bf}', '!', '~', ' ', '%',
    ] {
        let drawn = units(&ch.to_string(), &|_| true);
        assert_eq!(shown(&drawn[0]), ch.to_string(), "{ch:?}");
    }
}
