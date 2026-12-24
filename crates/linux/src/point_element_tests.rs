use std::collections::HashMap;
use std::time::Duration;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::{Bounds, Role};
use offhand_core::platform::{ElementHandle, RawElement};

use crate::atspi::Node;
use crate::point_element::{answer, descend, holds, settled, skipped};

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
    descend(&node("frame"), SLOW, |asked| Ok(says.get(asked).cloned()))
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
    let endless = descend(&node("frame"), SLOW, |asked| {
        deeper += 1;
        let child = node(&format!("n{deeper}"));
        Ok(Some((child, Some(asked.clone()))))
    });
    assert_eq!(endless.unwrap(), None);
}

#[test]
fn an_error_of_the_bus_ends_the_walk_with_it() {
    let error = Error::new(offhand_core::error::ErrorCode::Io, "the bus stopped");
    let walked = descend(&node("frame"), SLOW, |_| Err(error.clone()));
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

/// A wait no test walk reaches.
const SLOW: Duration = Duration::from_secs(60);

const PLACE: Bounds = Bounds {
    x: 10,
    y: 20,
    width: 30,
    height: 40,
};

/// What `answer` makes of a line that goes frame, box, button, with the
/// places `read` says for them, asked at (15, 25).
fn asked(
    places: Vec<Option<Bounds>>,
    read: Result<(), Error>,
) -> Result<Option<RawElement>, Error> {
    let says = app(&[
        ("frame", "box", Some("frame")),
        ("box", "button", Some("box")),
    ]);
    let read = |_line: Vec<Node>| {
        read?;
        let button = RawElement::new(ElementHandle(0), Role::Button, "Delete");
        Ok((button, places))
    };
    let step = |asked: &Node| Ok(says.get(asked).cloned());
    answer(&node("frame"), (15, 25), SLOW, step, read)
}

#[test]
fn the_element_is_the_last_of_the_line_when_every_element_of_it_holds_the_point() {
    let places = vec![Some(PLACE); 3];
    let found = asked(places, Ok(())).unwrap();
    assert_eq!(found.map(|one| one.name), Some("Delete".to_owned()));
}

#[test]
fn an_element_whose_place_does_not_hold_the_point_makes_the_answer_none() {
    let elsewhere = Bounds { x: 200, ..PLACE };
    // The deepest, an ancestor, and one with no place at all.
    assert_eq!(
        asked(vec![Some(PLACE), Some(PLACE), Some(elsewhere)], Ok(())),
        Ok(None)
    );
    assert_eq!(
        asked(vec![Some(PLACE), Some(elsewhere), Some(PLACE)], Ok(())),
        Ok(None)
    );
    assert_eq!(
        asked(vec![Some(PLACE), Some(PLACE), None], Ok(())),
        Ok(None)
    );
}

#[test]
fn an_element_gone_from_its_app_is_none_and_any_other_error_is_the_answer() {
    let gone = Error::new(ErrorCode::StaleRef, "gone");
    assert_eq!(asked(vec![], Err(gone)), Ok(None));
    let lost = Error::new(ErrorCode::Io, "the bus stopped");
    assert_eq!(asked(vec![], Err(lost.clone())), Err(lost));
}

#[test]
fn a_walk_whose_calls_each_answer_inside_the_time_ends_with_io_at_the_time_in_all() {
    // Each call takes 40 ms of a 100 ms limit: no call is late, the walk is.
    let began = std::time::Instant::now();
    let mut deeper = 0;
    let walked = descend(&node("frame"), Duration::from_millis(100), |asked| {
        std::thread::sleep(Duration::from_millis(40));
        deeper += 1;
        Ok(Some((node(&format!("n{deeper}")), Some(asked.clone()))))
    });
    assert_eq!(walked.unwrap_err().code, ErrorCode::Io);
    assert!(
        began.elapsed() < Duration::from_millis(400),
        "{:?}",
        began.elapsed()
    );
}

#[test]
fn an_answer_that_skips_levels_counts_only_for_a_look_that_stops_a_press() {
    let says = app(&[
        ("frame", "button", Some("section")),
        ("button", "button", Some("section")),
    ]);
    assert_eq!(walk(&says).unwrap(), None);
    let step = |asked: &Node| Ok(says.get(asked).cloned().map(|one| skipped(asked, one)));
    let line = descend(&node("frame"), SLOW, step).unwrap();
    assert_eq!(paths(line), ["frame", "button"]);
    // One of another app is still none.
    let mut other = node("button");
    other.app = ":1.8".to_owned();
    let step = |asked: &Node| Ok(Some(skipped(asked, (other.clone(), None))));
    assert_eq!(descend(&node("frame"), SLOW, step).unwrap(), None);
}

#[test]
fn an_app_that_skips_levels_is_asked_again_after_a_pause() {
    for (said, jumped, gives, paused) in [
        (true, true, "Pay now", 100),
        (true, false, "Next", 0),
        (false, true, "Next", 0),
    ] {
        let (mut says, mut slept) = (["Pay now", "Next"].to_vec(), Duration::ZERO);
        let look = || Ok((says.pop().unwrap(), jumped));
        let now = settled(said, |time| slept = time, look).unwrap();
        assert_eq!((now, slept), (gives, Duration::from_millis(paused)));
    }
}
