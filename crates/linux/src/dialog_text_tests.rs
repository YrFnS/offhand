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
    // Arabic (a script run the other way), an emoji (beyond two bytes),
    // a right-to-left override, and a letter the font has.
    let lines = units("a\u{627}\u{1F600}\u{202E}z \u{e9}", &latin);
    assert_eq!(shown(&lines[0]), "a\\u{627}\\u{1f600}\\u{202e}z \u{e9}");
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
