//! The rule that says which frame a window is, on what two stock GTK 3
//! programs said of their frames beside what X said of their windows
//! (`gtk3-demo --run=entry_buffer` and `gtk3-widget-factory` under openbox,
//! GTK 3.24, at-spi2-core 2.60), and on windows made up from those.

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Bounds;

use crate::bus::Bus;
use crate::bus_tests::LIMIT;
use crate::frame::{Frame, Shown, Unmatched, find, pick};
use crate::tree_tests::{APP, PROCESS, Thing, app};

pub(crate) const fn at(x: i32, y: i32, width: u32, height: u32) -> Bounds {
    Bounds {
        x,
        y,
        width,
        height,
    }
}

fn frame(name: &str, place: Option<Bounds>) -> Frame {
    Frame {
        name: name.to_owned(),
        place,
    }
}

/// A window that is not known to be the only one of its title.
pub(crate) fn shown(title: &str, inner: Bounds, outer: Bounds) -> Shown {
    Shown {
        title: title.to_owned(),
        inner,
        outer,
        alone: false,
    }
}

/// The window manager, where the rule has nothing to ask it.
pub(crate) fn never() -> Result<bool, Error> {
    panic!("the window manager was asked whether the window is the only one of its title")
}

/// The main window of the demo draws its own frame: one place.
const MAIN: Bounds = at(235, 184, 810, 656);
/// The demo's second window has the window manager's frame around it, and
/// the app gives the place of that.
const INNER: Bounds = at(440, 49, 400, 105);
const OUTER: Bounds = at(439, 29, 402, 126);

fn demo() -> [Frame; 2] {
    [
        frame("Application Class", Some(MAIN)),
        frame("Entry Buffer", Some(OUTER)),
    ]
}

#[test]
fn the_one_frame_with_the_windows_title_is_the_window() {
    let main = shown("Application Class", MAIN, MAIN);
    let second = shown("Entry Buffer", INNER, OUTER);
    assert_eq!(pick(&main, &demo()), Ok(0));
    assert_eq!(pick(&second, &demo()), Ok(1));
    // The title alone, where an app gives its frame no place, and then
    // only for the one window of its process that has the title. A place
    // says more than a title, whatever else has the title.
    let placeless = [
        frame("Application Class", None),
        frame("Entry Buffer", None),
    ];
    assert_eq!(pick(&second, &placeless), Err(Unmatched::Alike));
    let sole = Shown {
        alone: true,
        ..second
    };
    assert_eq!(pick(&sole, &placeless), Ok(1));
    // To the letter, and the whole of it: a name that starts with the
    // title is another name.
    for other in ["entry buffer", "Entry", "Entry Buffer "] {
        let other = shown(other, INNER, OUTER);
        assert_eq!(pick(&other, &placeless), Err(Unmatched::NoneNamed(2)));
    }
}

#[test]
fn a_frame_with_the_title_at_another_place_is_not_the_window() {
    // A window at the corner of the screen that was given the title of
    // the demo's main window: the frame of that title is where the main
    // window is, and is not read for this one.
    let corner = at(0, 0, 810, 656);
    let renamed = shown("Application Class", corner, corner);
    assert_eq!(pick(&renamed, &demo()), Err(Unmatched::Elsewhere));
    // Neither what the app draws in nor that with the frame around it.
    let shifted = shown("Entry Buffer", at(441, 49, 400, 105), at(440, 29, 402, 126));
    assert_eq!(pick(&shifted, &demo()), Err(Unmatched::Elsewhere));
    // The place of another frame of the app does not make it that frame.
    let swapped = shown("Entry Buffer", MAIN, MAIN);
    assert_eq!(pick(&swapped, &demo()), Err(Unmatched::Elsewhere));
}

#[test]
fn frames_with_one_title_are_told_apart_by_their_place_or_refused() {
    let twins = [
        frame("Untitled", Some(MAIN)),
        frame("Untitled", Some(OUTER)),
        frame("Other", Some(INNER)),
    ];
    assert_eq!(pick(&shown("Untitled", MAIN, MAIN), &twins), Ok(0));
    // The place with the window manager's frame, and the one without.
    assert_eq!(pick(&shown("Untitled", INNER, OUTER), &twins), Ok(1));
    let outer_as_inner = shown("Untitled", OUTER, at(0, 0, 9, 9));
    assert_eq!(pick(&outer_as_inner, &twins), Ok(1));
    // A frame with another name at the window's place does not count.
    let elsewhere = shown("Untitled", INNER, INNER);
    assert_eq!(pick(&elsewhere, &twins), Err(Unmatched::Several(2)));

    let stacked = [frame("Untitled", Some(MAIN)), frame("Untitled", Some(MAIN))];
    let window = shown("Untitled", MAIN, MAIN);
    assert_eq!(pick(&window, &stacked), Err(Unmatched::Several(2)));
    let placeless = [frame("Untitled", None), frame("Untitled", None)];
    assert_eq!(pick(&window, &placeless), Err(Unmatched::Several(2)));
}

#[test]
fn a_frame_with_another_name_is_the_window_only_by_its_place() {
    // `gtk3-widget-factory` names its window after itself and its frame
    // not at all.
    let whole = at(0, 0, 1366, 741);
    let window = shown("gtk3-widget-factory", whole, whole);
    assert_eq!(pick(&window, &[frame("", Some(whole))]), Ok(0));
    let two = [frame("", Some(MAIN)), frame("", Some(whole))];
    assert_eq!(pick(&window, &two), Ok(1));

    // One frame and one window are not thereby the same thing.
    let none = Err(Unmatched::NoneNamed(1));
    assert_eq!(pick(&window, &[frame("", None)]), none);
    assert_eq!(pick(&window, &[frame("", Some(MAIN))]), none);
    let stacked = [frame("", Some(whole)), frame("a", Some(whole))];
    assert_eq!(pick(&window, &stacked), Err(Unmatched::NoneNamed(2)));
    assert_eq!(pick(&window, &[]), Err(Unmatched::NoneNamed(0)));
}

fn things(names: [&'static str; 2]) -> Vec<Thing> {
    let thing = |path, name, extents, children| Thing {
        path,
        name,
        extents,
        children,
        ..Thing::default()
    };
    vec![
        thing("/root", "gtk3-demo", (0, 0, 0, 0), &["/main", "/second"]),
        thing("/main", names[0], (235, 184, 810, 656), &[]),
        thing("/second", names[1], (439, 29, 402, 126), &[]),
    ]
}

#[test]
fn the_frame_is_looked_for_among_the_apps_of_the_windows_process() {
    let fake = app("find", things(["Application Class", "Entry Buffer"]));
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus takes the connection");
    let second = shown("Entry Buffer", INNER, OUTER);
    let found = find(&mut bus, PROCESS, &second, never).expect("the frame is found");
    assert_eq!((found.app.as_str(), found.path.as_str()), (APP, "/second"));

    let corner = at(0, 0, 400, 105);
    let renamed = shown("Entry Buffer", corner, corner);
    let refused = find(&mut bus, PROCESS, &renamed, never).expect_err("a frame somewhere else");
    assert_eq!(refused.code, ErrorCode::Unsupported);
    let said = &refused.message;
    assert!(said.contains("is at another place on the screen"), "{said}");
}

#[test]
fn an_app_of_another_process_is_asked_nothing() {
    let fake = app("other", things(["Application Class", "Entry Buffer"]));
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus takes the connection");
    let second = shown("Entry Buffer", INNER, OUTER);
    let refused = find(&mut bus, PROCESS + 1, &second, never).expect_err("no app of that process");
    assert_eq!(refused.code, ErrorCode::Unsupported);
    let said = &refused.message;
    assert!(said.contains("shows no elements on the"), "{said}");
    // The bus was asked, for its greeting, who holds the registry's name
    // and whose each app is, and the registry; the app was not.
    let calls = fake.calls();
    assert_eq!(calls.len(), 4, "{calls:#?}");
    let to_the_app = calls.iter().any(|call| call.starts_with(APP));
    assert!(!to_the_app, "{calls:#?}");
}

#[test]
fn a_window_no_frame_can_be_told_to_be_is_refused_and_not_guessed() {
    let fake = app("twins", things(["Untitled", "Untitled"]));
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus takes the connection");
    let between = at(300, 100, 500, 300);
    let refused = find(
        &mut bus,
        PROCESS,
        &shown("Untitled", between, between),
        never,
    );
    let refused = refused.expect_err("two frames have the title");
    assert_eq!(refused.code, ErrorCode::Unsupported);
    let said = &refused.message;
    let both = said.contains("2 accessible frames") && said.contains("`Untitled`");
    assert!(both, "{said}");

    let refused = find(&mut bus, PROCESS, &shown("Other", between, between), never);
    let refused = refused.expect_err("no frame has the title");
    assert_eq!(refused.code, ErrorCode::Unsupported);
    let said = &refused.message;
    assert!(said.contains("none of the 2 accessible frames"), "{said}");
}
