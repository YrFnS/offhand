use std::collections::HashMap;

use offhand_core::error::Error;
use offhand_core::perception::Bounds;

use crate::atspi::Node;
use crate::point_element::{descend, holds};

fn node(path: &str) -> Node {
    Node {
        app: ":1.7".to_owned(),
        path: path.to_owned(),
    }
}

/// What an app says: for each element, the one it names at the point and
/// that one's parent as the app says it.
fn app(says: &[(&str, &str, Option<&str>)]) -> HashMap<Node, (Node, Option<Node>)> {
    let says = says.iter();
    let says = says.map(|(at, child, parent)| (node(at), (node(child), parent.map(node))));
    says.collect()
}

fn walk(says: &HashMap<Node, (Node, Option<Node>)>) -> Result<Option<Vec<Node>>, Error> {
    descend(&node("frame"), |asked| Ok(says.get(asked).cloned()))
}

fn paths(line: Option<Vec<Node>>) -> Vec<String> {
    line.unwrap_or_default()
        .into_iter()
        .map(|n| n.path)
        .collect()
}

#[test]
fn the_deepest_element_is_found_by_asking_each_answer_in_turn() {
    let says = app(&[
        ("frame", "box", Some("frame")),
        ("box", "button", Some("box")),
        ("button", "button", Some("box")),
    ]);
    assert_eq!(paths(walk(&says).unwrap()), ["frame", "box", "button"]);
    // An element that names nothing is the deepest as well.
    let says = app(&[("frame", "box", Some("frame"))]);
    assert_eq!(paths(walk(&says).unwrap()), ["frame", "box"]);
}

#[test]
fn a_line_that_ends_at_the_frame_is_no_answer() {
    assert_eq!(walk(&app(&[])).unwrap(), None);
    assert_eq!(walk(&app(&[("frame", "frame", None)])).unwrap(), None);
}

#[test]
fn an_element_that_is_not_the_asked_ones_child_is_of_another_window() {
    // The app names an element whose parent is another frame, or has none.
    let says = app(&[("frame", "other", Some("frame-two"))]);
    assert_eq!(walk(&says).unwrap(), None);
    let says = app(&[("frame", "other", None)]);
    assert_eq!(walk(&says).unwrap(), None);
    // Deeper down as well: the first two steps are right, the third is not.
    let says = app(&[
        ("frame", "box", Some("frame")),
        ("box", "stray", Some("elsewhere")),
    ]);
    assert_eq!(walk(&says).unwrap(), None);
}

#[test]
fn a_line_that_loops_or_never_ends_is_no_answer() {
    let says = app(&[
        ("frame", "box", Some("frame")),
        ("box", "frame", Some("box")),
    ]);
    assert_eq!(walk(&says).unwrap(), None);
    let mut deeper = 0;
    let endless = descend(&node("frame"), |asked| {
        deeper += 1;
        let child = node(&format!("n{deeper}"));
        Ok(Some((child, Some(asked.clone()))))
    });
    assert_eq!(endless.unwrap(), None);
}

#[test]
fn an_error_of_the_bus_ends_the_walk_with_it() {
    let error = Error::new(offhand_core::error::ErrorCode::Io, "the bus stopped");
    let walked = descend(&node("frame"), |_| Err(error.clone()));
    assert_eq!(walked, Err(error));
}

#[test]
fn a_place_holds_the_point_inside_it_with_its_first_pixel_and_not_past_its_last() {
    let place = Some(Bounds {
        x: 10,
        y: 20,
        width: 30,
        height: 40,
    });
    assert!(holds(place, 10, 20));
    assert!(holds(place, 39, 59));
    assert!(!holds(place, 40, 59));
    assert!(!holds(place, 39, 60));
    assert!(!holds(place, 9, 20));
    assert!(!holds(None, 10, 20));
}
