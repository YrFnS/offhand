//! The rule that says which frame a window is, on what two stock GTK 3
//! programs said of their frames beside what X said of their windows
//! (`gtk3-demo --run=entry_buffer` and `gtk3-widget-factory` under openbox,
//! GTK 3.24, at-spi2-core 2.60), and on windows made up from those.

use offhand_core::error::ErrorCode;
use offhand_core::perception::Bounds;
use offhand_core::platform::ElementHandle;

use crate::bus::Bus;
use crate::bus_tests::{Fake, LIMIT, back, member};
use crate::frame::{Frame, Shown, Unmatched, find, pick};
use crate::tree::{read_one, read_tree};
use crate::tree_tests::{APP, PROCESS, SHOWN, Thing, app, flat, node, says};

const fn at(x: i32, y: i32, width: u32, height: u32) -> Bounds {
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

fn shown(title: &str, inner: Bounds, outer: Bounds) -> Shown {
    Shown {
        title: title.to_owned(),
        inner,
        outer,
        alone: true,
    }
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
    // only for the one window of its process that has the title.
    let placeless = [
        frame("Application Class", None),
        frame("Entry Buffer", None),
    ];
    assert_eq!(pick(&second, &placeless), Ok(1));
    let twin = Shown {
        alone: false,
        ..second
    };
    assert_eq!(pick(&twin, &placeless), Err(Unmatched::Alike));
    // A place says more than a title, whatever else has the title.
    assert_eq!(pick(&twin, &demo()), Ok(1));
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
    let found = find(&mut bus, PROCESS, &second).expect("the frame is found");
    assert_eq!((found.app.as_str(), found.path.as_str()), (APP, "/second"));

    let corner = at(0, 0, 400, 105);
    let renamed = shown("Entry Buffer", corner, corner);
    let refused = find(&mut bus, PROCESS, &renamed).expect_err("a frame somewhere else");
    assert_eq!(refused.code, ErrorCode::Unsupported);
    let said = &refused.message;
    assert!(said.contains("is at another place on the screen"), "{said}");
}

#[test]
fn an_app_of_another_process_is_asked_nothing() {
    let fake = app("other", things(["Application Class", "Entry Buffer"]));
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus takes the connection");
    let second = shown("Entry Buffer", INNER, OUTER);
    let refused = find(&mut bus, PROCESS + 1, &second).expect_err("no app of that process");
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
    let refused = find(&mut bus, PROCESS, &shown("Untitled", between, between));
    let refused = refused.expect_err("two frames have the title");
    assert_eq!(refused.code, ErrorCode::Unsupported);
    let said = &refused.message;
    let both = said.contains("2 accessible frames") && said.contains("`Untitled`");
    assert!(both, "{said}");

    let refused = find(&mut bus, PROCESS, &shown("Other", between, between));
    let refused = refused.expect_err("no frame has the title");
    assert_eq!(refused.code, ErrorCode::Unsupported);
    let said = &refused.message;
    assert!(said.contains("none of the 2 accessible frames"), "{said}");
}

/// An app that says where its things are as GTK 4.22 does: in their window
/// when it is asked that, and at the corner of the screen when it is asked
/// where on the screen.
fn gtk4(test: &str, things: Vec<Thing>) -> Fake {
    Fake::start(test, move |call| {
        let on_screen = call.body().deserialize::<u32>().ok() == Some(0);
        if member(call) == "GetExtents" && on_screen {
            let header = call.header();
            let path = header.path()?.as_str();
            let thing = things.iter().find(|thing| thing.path == path)?;
            let (_, _, width, height) = thing.extents;
            return back(call, &((0, 0, width, height),));
        }
        says(&things, call)
    })
}

/// An app with two frames of the names `names`: in the first a box of
/// three controls, one below the other, and in the second one control,
/// each with its place in its window.
fn boxed(names: [&'static str; 2]) -> Vec<Thing> {
    let thing = |path, name, extents, children| Thing {
        path,
        name,
        extents,
        children,
        states: SHOWN,
        offers: &["Component"],
        ..Thing::default()
    };
    vec![
        thing("/root", "sample", (0, 0, 0, 0), &["/main", "/second"]),
        thing("/main", names[0], (0, 0, 200, 120), &["/box"]),
        thing("/second", names[1], (0, 0, 300, 90), &["/lone"]),
        thing("/lone", "Lone", (10, 30, 50, 20), &[]),
        thing(
            "/box",
            "",
            (0, 0, 200, 120),
            &["/press", "/agree", "/field"],
        ),
        thing("/press", "Press", (0, 0, 200, 34), &[]),
        thing("/agree", "Agree", (0, 34, 200, 22), &[]),
        thing("/field", "", (0, 56, 200, 30), &[]),
    ]
}

/// A window titled `Sample`, as large as the first frame of `boxed` and
/// away from the corner of the screen.
fn sample() -> Shown {
    shown("Sample", at(300, 200, 200, 120), at(299, 180, 202, 141))
}

#[test]
fn a_frame_of_an_app_that_gives_no_place_is_the_window_by_its_title_alone() {
    let fake = gtk4("placeless", boxed(["Sample", "Other"]));
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus takes the connection");
    let found = find(&mut bus, PROCESS, &sample()).expect("the frame is found");
    assert_eq!(found.path, "/main");
    assert!(bus.placeless);

    // Nothing in it is read as lying at the corner of the screen: not in
    // the read of the window, and not in a later read of one element.
    let (tree, kept) = read_tree(&mut bus, found, 100, &mut 1).expect("the tree is read");
    let all = flat(&tree);
    assert_eq!(all.len(), 5);
    assert!(all.iter().all(|one| one.bounds.is_none()));
    let press = kept.iter().find(|one| one.node.path == "/press");
    let press = press.expect("the button is kept");
    assert!(press.placeless);
    let mut later = Bus::open(&fake.door(), LIMIT).expect("the bus takes the connection");
    let again = read_one(&mut later, press, ElementHandle(9)).expect("it is read again");
    assert_eq!((again.name.as_str(), again.bounds), ("Press", None));
    // It is the rule that leaves the places out: the app gives them, wrong.
    let (corner, _) = read_tree(&mut later, node("/main"), 100, &mut 1).expect("read");
    assert!(flat(&corner).iter().all(|one| one.bounds.is_some()));
}

#[test]
fn a_frame_at_the_corner_stays_refused_unless_all_of_the_rule_holds() {
    let refusal = |fake: &Fake, window: &Shown| {
        let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus takes the connection");
        let refused = find(&mut bus, PROCESS, window).expect_err("no frame is the window");
        assert_eq!(refused.code, ErrorCode::Unsupported);
        assert!(!bus.placeless);
        refused.message
    };
    // An app that gives places: its frame at the corner of the screen is
    // the frame of a window that is there, and not of this one.
    let placed = app("placed", boxed(["Sample", "Other"]));
    let said = refusal(&placed, &sample());
    assert!(said.contains("is at another place on the screen"), "{said}");

    let fake = gtk4("refused", boxed(["Sample", "Other"]));
    // One element alone, said to be at the corner of the screen and away
    // from that of its window, does not show that its app gives no place.
    let bare = Shown {
        title: "Other".to_owned(),
        ..sample()
    };
    let said = refusal(&fake, &bare);
    assert!(said.contains("is at another place on the screen"), "{said}");
    // Two windows of the process have the title.
    let twin = Shown {
        alone: false,
        ..sample()
    };
    let said = refusal(&fake, &twin);
    assert!(said.contains("not the only one of that process"), "{said}");
    // Two frames have it.
    let twins = gtk4("two-frames", boxed(["Sample", "Sample"]));
    let said = refusal(&twins, &sample());
    assert!(said.contains("2 accessible frames"), "{said}");
}

#[test]
fn a_window_at_the_corner_of_the_screen_keeps_its_places_only_from_an_app_that_gives_them() {
    let corner = at(0, 0, 200, 120);
    let window = shown("Sample", corner, corner);
    let found = |fake: &Fake| {
        let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus takes the connection");
        let found = find(&mut bus, PROCESS, &window).expect("the frame is found");
        (found.path, bus.placeless)
    };
    // The frame is where the window is, and what is in it is where it says.
    let placed = app("placed-corner", boxed(["Sample", "Other"]));
    assert_eq!(found(&placed), ("/main".to_owned(), false));
    // An app that puts everything at that corner says nothing of a place
    // by it, so the title is what picks the frame.
    let fake = gtk4("corner", boxed(["Sample", "Other"]));
    assert_eq!(found(&fake), ("/main".to_owned(), true));
    let renamed = gtk4("corner-renamed", boxed(["Renamed", "Other"]));
    let mut bus = Bus::open(&renamed.door(), LIMIT).expect("the bus takes the connection");
    let refused = find(&mut bus, PROCESS, &window).expect_err("no frame has the title");
    assert!(refused.message.contains("none of the 2 accessible frames"));
    assert!(!bus.placeless);
}
