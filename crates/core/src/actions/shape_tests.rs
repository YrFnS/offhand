//! The lines that draw, and what each needs.

use super::{Command, Place, Shape, ShapeKind, parse_line};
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
                at: Place::Element(42),
                label: label.map(str::to_owned),
                colour,
            };
            assert_eq!(parse_line(&line), Ok(Command::Shape(shape)), "{line}");
        }
    }
}

#[test]
fn a_shape_may_be_at_a_pixel_or_over_the_area_between_two() {
    for kind in ShapeKind::ALL {
        for (place, at) in [
            ("640,400", Place::Point(640, 400)),
            ("100,200 400,350", Place::Area((100, 200), (400, 350))),
        ] {
            let line = format!("{} {place} \"Here\" orange", kind.word());
            let shape = Shape {
                kind,
                at,
                label: Some("Here".to_owned()),
                colour: Colour::Orange,
            };
            assert_eq!(shape.element(), None);
            let parsed = parse_line(&line);
            assert_eq!(parsed, Ok(Command::Shape(shape)), "{line}");
            assert_eq!(parsed.map(|line| line.to_string()), Ok(line));
        }
    }
}

#[test]
fn say_is_a_text_at_no_place_and_a_line_of_its_own_word() {
    let said = parse_line("say \"Saving the file\" blue").expect("a line");
    let Command::Shape(shape) = &said else {
        panic!("a line that draws: {said:?}");
    };
    assert_eq!((shape.at, shape.word()), (Place::Screen, "say"));
    assert_eq!(shape.label.as_deref(), Some("Saving the file"));
    assert_eq!(said.to_string(), "say \"Saving the file\" blue");
    // A name in quotes is an element for a shape, and never for `say`.
    let named = parse_line("note \"Name\" \"Saving\"").expect("a line");
    assert!(matches!(named, Command::Named(_)), "{named:?}");
    assert!(parse_line("say \"Name\" \"Saving\"").is_err());
}
