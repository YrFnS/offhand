//! The lines that draw, and what each needs.

use super::{Command, Shape, ShapeKind, parse_line};
use crate::platform::Colour;

#[test]
fn a_shape_has_an_element_and_may_have_a_text_and_a_colour() {
    for kind in ShapeKind::ALL
        .into_iter()
        .filter(|kind| *kind != ShapeKind::Note)
    {
        for (rest, label, colour) in [
            ("", None, Colour::Red),
            (" blue", None, Colour::Blue),
            (" \"Dark mode\"", Some("Dark mode"), Colour::Red),
            (" \"Dark mode\" green", Some("Dark mode"), Colour::Green),
        ] {
            let line = format!("{} #42{rest}", kind.word());
            let shape = Shape {
                kind,
                element: 42,
                label: label.map(str::to_owned),
                colour,
            };
            assert_eq!(parse_line(&line), Ok(Command::Shape(shape)), "{line}");
        }
    }
}

#[test]
fn a_text_longer_than_a_line_is_refused() {
    let line = |chars| format!("note #1 \"{}\"", "x".repeat(chars));
    assert!(parse_line(&line(120)).is_ok());
    let long = parse_line(&line(121)).expect_err("too long");
    assert!(long.message.contains("120 characters"), "{long}");
}
