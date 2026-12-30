//! Each shape points at its element and leaves it to be read.

use super::shapes::add;
use crate::actions::{Place, Shape, ShapeKind};
use crate::perception::Bounds;
use crate::platform::{At, Colour, Drawing};

const AT: Bounds = Bounds {
    x: 300,
    y: 200,
    width: 100,
    height: 40,
};
const SCREEN: Bounds = Bounds {
    x: 0,
    y: 0,
    width: 800,
    height: 600,
};

fn drawn(kind: ShapeKind, at: Bounds, label: Option<&str>) -> Drawing {
    let mut drawing = Drawing::default();
    let shape = Shape {
        kind,
        at: Place::Element(1),
        label: label.map(str::to_owned),
        colour: Colour::Blue,
    };
    add(&mut drawing, &shape, at, Some(SCREEN));
    drawing
}

fn covers(drawing: &Drawing, x: i32, y: i32) -> bool {
    let mut parts = drawing.forms.iter().flat_map(|form| &form.parts);
    parts.any(|part| part.holds(x, y))
}

#[test]
fn no_shape_lies_on_its_element() {
    for kind in ShapeKind::ALL {
        let drawing = drawn(kind, AT, Some("here"));
        assert_eq!(
            drawing.forms.is_empty(),
            kind == ShapeKind::Note,
            "{kind:?}"
        );
        for x in 300..400 {
            for y in 200..240 {
                assert!(!covers(&drawing, x, y), "{kind:?} at {x},{y}");
            }
        }
        let [label] = &drawing.labels[..] else {
            panic!("one label: {drawing:?}");
        };
        let At::Point(x, y) = label.at else {
            panic!("at a point: {label:?}");
        };
        assert!(x == 300 && y > 240, "{kind:?}: below it, at {y}");
    }
}

#[test]
fn a_circle_closes_around_the_corners() {
    let circle = drawn(ShapeKind::Circle, AT, None);
    // From the middle of the element in each direction there is a line.
    let meets = |step: (i32, i32)| {
        let points = (0..200).map(|far| (350 + step.0 * far, 220 + step.1 * far));
        points
            .into_iter()
            .filter(|(x, y)| covers(&circle, *x, *y))
            .count()
    };
    for step in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1)] {
        assert!(meets(step) >= 3, "{step:?}: {}", meets(step));
    }
    // The rows have no gap.
    let rows: Vec<i32> = circle.forms[0].parts.iter().map(|part| part.y).collect();
    let (first, last) = (rows[0], rows[rows.len() - 1]);
    assert!((first..=last).all(|row| rows.contains(&row)));
}

#[test]
fn an_arrow_comes_from_where_there_is_room() {
    let tip = |at: Bounds| {
        let arrow = drawn(ShapeKind::Arrow, at, None);
        let parts = &arrow.forms[0].parts;
        let left = parts.iter().map(|part| part.x).min();
        let right = parts.iter().map(|part| part.x + part.width as i32).max();
        (left.expect("a part"), right.expect("a part"))
    };
    assert_eq!(tip(AT), (224, 296), "from its left, up to it");
    let edge = Bounds { x: 10, ..AT };
    assert_eq!(tip(edge), (114, 186), "from its right");
}

#[test]
fn the_text_goes_above_an_element_at_the_lower_edge() {
    let low = Bounds { y: 555, ..AT };
    let drawing = drawn(ShapeKind::Note, low, Some("here"));
    let At::Point(_, y) = drawing.labels[0].at else {
        panic!("at a point");
    };
    assert!(y < 555, "{y}");
}

#[test]
fn two_texts_do_not_lie_one_over_the_other() {
    let mut drawing = drawn(ShapeKind::Note, AT, Some("one"));
    let shape = Shape {
        kind: ShapeKind::Circle,
        at: Place::Element(2),
        label: Some("two".to_owned()),
        colour: Colour::Red,
    };
    for _ in 0..2 {
        add(&mut drawing, &shape, AT, Some(SCREEN));
    }
    let at = drawing.labels.iter().map(|label| match label.at {
        At::Point(_, y) => y,
        At::Corner(_) => panic!("at a point"),
    });
    let mut rows: Vec<i32> = at.collect();
    rows.sort_unstable();
    assert!(rows.windows(2).all(|two| two[1] - two[0] >= 32), "{rows:?}");
}
