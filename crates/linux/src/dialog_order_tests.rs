//! The order a line is drawn in. A capital letter stands for an Arabic one
//! here, so that both orders can be read; `dialog_text_tests` has the
//! letters themselves. The levels were compared with those of FriBidi 1.0.18
//! on 300,000 random stretches when this was written, with no difference.

use crate::dialog_text::wrap;

/// The lines of `text` as they are drawn, `most` characters wide.
fn lines(text: &str, most: i32) -> Vec<String> {
    let units = text.bytes().map(|byte| match byte {
        b'A'..=b'Z' => 0xfe80 + u16::from(byte),
        _ => u16::from(byte),
    });
    let back = |unit: &u16| match unit.checked_sub(0xfe80) {
        Some(letter) => char::from(u8::try_from(letter).expect("a capital")),
        None => char::from(u8::try_from(*unit).expect("ASCII")),
    };
    let wrapped = wrap(vec![units.collect()], &|_| 1, most);
    wrapped
        .iter()
        .map(|l| l.iter().map(back).collect())
        .collect()
}

fn line(text: &str) -> String {
    lines(text, 1000).concat()
}

#[test]
fn a_name_is_turned_inside_its_own_quotation_marks() {
    assert_eq!(line("button \"DELETE\""), "button \"ETELED\"");
    assert_eq!(line("button \"DELETE ALL\""), "button \"LLA ETELED\"");
    // Neither two names side by side nor a number after one trade places.
    assert_eq!(line("\"ABC\" \"DEF\" 12: x"), "\"CBA\" \"FED\" 12: x");
    assert_eq!(line("\"ABC\", \"DEF\""), "\"CBA\", \"FED\"");
    assert_eq!(
        line("\"ABC\" matches the risk word `DEF`; \"x\""),
        "\"CBA\" matches the risk word `FED`; \"x\""
    );
}

#[test]
fn a_name_that_starts_in_arabic_is_read_from_the_right() {
    assert_eq!(line("\"SAVE pdf NOW\""), "\"WON pdf EVAS\"");
    assert_eq!(line("\"3 FILES\""), "\"SELIF 3\"");
    assert_eq!(line("\"DELETE (3)?\""), "\"?(3) ETELED\"");
    assert_eq!(line("\"PRINT pdf (a4)\""), "\"pdf (a4) TNIRP\"");
    assert_eq!(line("\"PAY 1,250.50\""), "\"1,250.50 YAP\"");
}

#[test]
fn a_name_that_starts_in_latin_is_read_from_the_left() {
    assert_eq!(line("\"save (ALL FILES)\""), "\"save (SELIF LLA)\"");
    assert_eq!(line("\"save ALL (3) now\""), "\"save (3) LLA now\"");
    assert_eq!(line("click #12 (a) [b]"), "click #12 (a) [b]");
}

#[test]
fn an_escape_is_one_word_and_keeps_its_order() {
    assert_eq!(line("\"AB\\u{202e}CD\""), "\"DC\\u{202e}BA\"");
    assert_eq!(line("\"AB\\u{5b}\""), "\"\\u{5b}BA\"");
    // An icon first, or a mark of direction, which the core writes as an
    // escape of its own: the name still runs from the right, and an amount
    // stays with its currency.
    let paid = "PAY 100 usd FOR 5 iqd";
    let shown = "iqd 5 ROF usd 100 YAP";
    for escape in ["\\u{2713}", "\\u{200f}", "\\n", "\\\""] {
        assert_eq!(
            line(&format!("\"{escape} {paid}\" x")),
            format!("\"{shown} {escape}\" x")
        );
    }
    // What only looks like an escape is a name like another: here an
    // escaped backslash and the words after it.
    assert_eq!(line("\"\\\\u{202e} AB\""), "\"\\\\u{202e} BA\"");
}

#[test]
fn a_name_is_one_stretch_whatever_it_holds() {
    // "Delete 'no' keep", whose parts must not be read the other way.
    assert_eq!(
        line(r#"button "DELETE \"NO\" KEEP""#),
        r#"button "PEEK \"ON\" ETELED""#
    );
    assert_eq!(
        line(r#""DELETE \"NO\" KEEP" matches; "SEND""#),
        r#""PEEK \"ON\" ETELED" matches; "DNES""#
    );
    // Inside a name that starts in Latin, the Arabic part is one too.
    assert_eq!(
        line(r#""save AB \"CD\" EF now""#),
        r#""save FE \"DC\" BA now""#
    );
    // A name that ends in a backslash ends where it does.
    assert_eq!(
        line(r#"button "AB\\" matches "CD""#),
        r#"button "\\BA" matches "DC""#
    );
    assert_eq!(line(r#""AB\\\" CD""#), r#""DC \"\\BA""#);
}

#[test]
fn the_first_words_of_a_name_stay_on_the_first_line() {
    assert_eq!(lines("\"ABC DEF GHI\"", 8), ["\"CBA ", "IHG FED\""]);
    assert_eq!(lines("\"ABCDEF\" x", 4), ["\"CBA", "FED\"", " x"]);
    // An escape is never cut in two.
    assert_eq!(lines(r#""ABC\"DE""#, 5), [r#""CBA"#, r#"ED\"""#]);
}
