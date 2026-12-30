//! The rule of `frame` for an app that gives no place on the screen, as
//! GTK 4 does from 4.12 on (by its source; 4.22 on a display): what its
//! elements have to show, what stays refused, and what is read then.

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::ElementHandle;

use crate::bus::Bus;
use crate::bus_tests::{Fake, LIMIT, back, member, refuse};
use crate::frame::{Proof, Shown, find, placeless};
use crate::frame_tests::{at, never, shown};
use crate::tree::{read_one, read_tree};
use crate::tree_tests::{PROCESS, SHOWN, Thing, app, flat, node, says};

type Place = (i32, i32, i32, i32);

/// An app made of `things` that says where one is in its window when it is
/// asked that, and what `screen` makes of it when it is asked where on the
/// screen: None is no answer but a refusal.
fn saying(test: &str, things: Vec<Thing>, screen: fn(&Thing) -> Option<Place>) -> Fake {
    Fake::start(test, move |call| {
        let on_screen = call.body().deserialize::<u32>().ok() == Some(0);
        if member(call) == "GetExtents" && on_screen {
            let header = call.header();
            let path = header.path()?.as_str();
            let thing = things.iter().find(|thing| thing.path == path)?;
            return match screen(thing) {
                Some(place) => back(call, &(place,)),
                None => refuse(call, "org.freedesktop.DBus.Error.UnknownMethod"),
            };
        }
        says(&things, call)
    })
}

/// As GTK 4 says it: at the corner of the screen, with its size. And for
/// the things of these names: `mute` does not answer, `sized` answers with
/// another size, and `placed` with a place away from the corner.
fn corner(thing: &Thing) -> Option<Place> {
    let (x, y, width, height) = thing.extents;
    match thing.name {
        "mute" => None,
        "sized" => Some((0, 0, width + 1, height)),
        "placed" => Some((x + 300, y + 200, width, height)),
        _ => Some((0, 0, width, height)),
    }
}

fn gtk4(test: &str, things: Vec<Thing>) -> Fake {
    saying(test, things, corner)
}

fn thing(
    path: &'static str,
    name: &'static str,
    extents: Place,
    children: &'static [&'static str],
) -> Thing {
    Thing {
        path,
        name,
        extents,
        children,
        states: SHOWN,
        offers: &["Component"],
        ..Thing::default()
    }
}

/// An app with two frames of the names `names`: in the first a box of
/// three controls, one below the other, and in the second one control,
/// each with its place in its window.
fn boxed(names: [&'static str; 2]) -> Vec<Thing> {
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

fn open(fake: &Fake) -> Bus {
    Bus::open(&fake.door(), LIMIT).expect("the bus takes the connection")
}

#[test]
fn a_frame_of_an_app_that_gives_no_place_is_the_window_by_its_title_alone() {
    let fake = gtk4("placeless", boxed(["Sample", "Other"]));
    let mut bus = open(&fake);
    // The window manager is asked once, and what it says decides.
    let mut asked = 0;
    let alone = || {
        asked += 1;
        Ok(true)
    };
    let found = find(&mut bus, PROCESS, &sample(), alone).expect("the frame is found");
    assert_eq!((found.path.as_str(), asked), ("/main", 1));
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
    let mut later = open(&fake);
    let again = read_one(&mut later, press, ElementHandle(9)).expect("it is read again");
    assert_eq!((again.name.as_str(), again.bounds), ("Press", None));
    // It is the rule that leaves the places out: the app gives them, wrong.
    let (corner, _) = read_tree(&mut later, node("/main"), 100, &mut 1).expect("read");
    assert!(flat(&corner).iter().all(|one| one.bounds.is_some()));
}

/// What `find` refuses the window with, over a new connection.
fn refusal(fake: &Fake, window: &Shown, alone: fn() -> Result<bool, Error>) -> String {
    let mut bus = open(fake);
    let refused = find(&mut bus, PROCESS, window, alone).expect_err("no frame is the window");
    assert_eq!(refused.code, ErrorCode::Unsupported);
    assert!(!bus.placeless);
    refused.message
}

#[test]
fn a_frame_at_the_corner_stays_refused_unless_all_of_the_rule_holds() {
    // An app that gives places: its frame at the corner of the screen is
    // the frame of a window that is there, and not of this one.
    let placed = app("placed", boxed(["Sample", "Other"]));
    let said = refusal(&placed, &sample(), never);
    assert!(said.contains("is at another place on the screen"), "{said}");

    let fake = gtk4("refused", boxed(["Sample", "Other"]));
    // One element alone, said to be at the corner of the screen and away
    // from that of its window, does not show that its app gives no place.
    let bare = shown("Other", sample().inner, sample().outer);
    let said = refusal(&fake, &bare, never);
    assert!(said.contains("is at another place on the screen"), "{said}");
    // The window manager does not list the window as the only one of its
    // process with the title.
    let said = refusal(&fake, &sample(), || Ok(false));
    assert!(said.contains("as the only one of that process"), "{said}");
    // And what the window manager cannot be asked is no yes.
    let mut bus = open(&fake);
    let lost = || Err(Error::new(ErrorCode::Io, "the X server stopped answering"));
    let failed = find(&mut bus, PROCESS, &sample(), lost).expect_err("nobody said");
    assert_eq!((failed.code, bus.placeless), (ErrorCode::Io, false));
    // Two frames have the title.
    let twins = gtk4("two-frames", boxed(["Sample", "Sample"]));
    let said = refusal(&twins, &sample(), never);
    assert!(said.contains("2 accessible frames"), "{said}");
}

#[test]
fn a_window_at_the_corner_of_the_screen_keeps_its_places_only_from_an_app_that_gives_them() {
    let whole = at(0, 0, 200, 120);
    let window = shown("Sample", whole, whole);
    let found = |fake: &Fake, window: &Shown, alone: fn() -> Result<bool, Error>| {
        let mut bus = open(fake);
        let found = find(&mut bus, PROCESS, window, alone).expect("the frame is found");
        (found.path, bus.placeless)
    };
    // The frame is where the window is, and what is in it is where it
    // says: its app says of one thing that it is away from that corner.
    let placed = app("placed-corner", boxed(["Sample", "Other"]));
    assert_eq!(found(&placed, &window, never), ("/main".to_owned(), false));
    // An app that puts everything at that corner says nothing of a place
    // by it, so the title is what picks the frame, and the window manager
    // has to know the window as the only one of that title.
    let fake = gtk4("corner", boxed(["Sample", "Other"]));
    let by_title = found(&fake, &window, || Ok(true));
    assert_eq!(by_title, ("/main".to_owned(), true));
    let said = refusal(&fake, &window, || Ok(false));
    assert!(said.contains("as the only one of that process"), "{said}");

    // One element that cannot be where its app says, and none that is
    // anywhere else: no proof, so the frame is the window by its place and
    // its size, with nothing asked of the window manager, and what is in it
    // has no place.
    let small = at(0, 0, 300, 90);
    let other = shown("Other", small, small);
    assert_eq!(found(&fake, &other, never), ("/second".to_owned(), true));
    // A frame of another size than the window is not at its place.
    let taller = at(0, 0, 300, 91);
    let said = refusal(&fake, &shown("Other", taller, taller), never);
    assert!(said.contains("is at another place on the screen"), "{said}");
    // With nothing in the frame but what is at the corner of its window,
    // nothing shows that the app gives places, and none is read: of an app
    // that gives none, and of one that gives them, which answers the same.
    let filled = || {
        vec![
            thing("/root", "sample", (0, 0, 0, 0), &["/main"]),
            thing("/main", "Sample", (0, 0, 200, 120), &["/fill"]),
            thing("/fill", "", (0, 0, 200, 120), &[]),
        ]
    };
    let none = ("/main".to_owned(), true);
    let gives_none = gtk4("corner-filled", filled());
    assert_eq!(found(&gives_none, &window, never), none);
    let gives = app("corner-filled-true", filled());
    assert_eq!(found(&gives, &window, never), none);

    let renamed = gtk4("corner-renamed", boxed(["Renamed", "Other"]));
    let said = refusal(&renamed, &window, never);
    assert!(said.contains("none of the 2 accessible frames"), "{said}");
}

/// What the elements `children` of a frame show, of these: `/origin` is at
/// the corner of its window, `/empty` covers no pixel, `/sized` and `/mute`
/// are as `corner` has them, `/one` and `/same` are at one place, `/two` at
/// another, `/placed` is where it says, and `/over` holds it.
fn shows(test: &str, children: &'static [&'static str]) -> Proof {
    let things = vec![
        thing("/main", "Sample", (0, 0, 200, 120), children),
        thing("/origin", "", (0, 0, 200, 30), &[]),
        thing("/empty", "", (0, 30, 0, 0), &[]),
        thing("/sized", "sized", (0, 40, 200, 20), &[]),
        thing("/mute", "mute", (0, 60, 200, 20), &[]),
        thing("/one", "", (0, 90, 200, 20), &[]),
        thing("/same", "", (0, 90, 100, 20), &[]),
        thing("/two", "", (10, 100, 50, 10), &[]),
        thing("/placed", "placed", (5, 95, 20, 10), &[]),
        thing("/over", "", (0, 90, 200, 20), &["/placed"]),
    ];
    let fake = gtk4(test, things);
    placeless(&mut open(&fake), &node("/main")).expect("the app answers")
}

#[test]
fn only_an_element_away_from_its_windows_corner_with_one_size_that_covers_pixels_decides() {
    // At the corner of its window, of no size, of two sizes, unread.
    let none = &["/origin", "/empty", "/sized", "/mute"];
    assert_eq!(shows("none", none), Proof::Nothing);
    assert_eq!(shows("no-children", &[]), Proof::Nothing);
    // One that decides beside one at the corner is one, and so are two at
    // one place in their window.
    assert_eq!(shows("one", &["/origin", "/one"]), Proof::One);
    let same = &["/origin", "/empty", "/sized", "/mute", "/one", "/same"];
    assert_eq!(shows("same", same), Proof::One);
    // Two at two places are the proof.
    assert_eq!(shows("two", &["/origin", "/one", "/two"]), Proof::NoPlace);
    // One that is where it says ends it, wherever it comes: before the
    // others, after them, or a level below the one that was found.
    assert_eq!(shows("placed", &["/placed", "/one", "/two"]), Proof::Places);
    assert_eq!(shows("last", &["/one", "/two", "/placed"]), Proof::Places);
    assert_eq!(shows("below", &["/origin", "/over"]), Proof::Places);
}

/// A name that lives as long as the test's process.
fn kept(name: String) -> &'static str {
    name.leak()
}

/// The two elements that are the proof together.
fn pair() -> [Thing; 2] {
    [
        thing("/one", "", (0, 90, 200, 20), &[]),
        thing("/two", "", (10, 100, 50, 10), &[]),
    ]
}

#[test]
fn eight_levels_below_the_frame_are_asked_and_no_more() {
    // `links` boxes, one in the other and each at the corner of the
    // window, with the two in the last: they are `links` + 1 levels down.
    let deep = |test: &str, links: usize| {
        let paths = (0..links).map(|nth| kept(format!("/box{nth}")));
        let paths: Vec<&'static str> = paths.collect();
        let mut things = vec![thing("/main", "Sample", (0, 0, 200, 120), &[])];
        for path in &paths {
            let last = things.last_mut().expect("the frame");
            last.children = vec![*path].leak();
            things.push(thing(path, "", (0, 0, 200, 120), &[]));
        }
        things.last_mut().expect("the frame").children = &["/one", "/two"];
        things.extend(pair());
        let fake = gtk4(test, things);
        placeless(&mut open(&fake), &node("/main")).expect("the app answers")
    };
    assert_eq!(deep("level-1", 0), Proof::NoPlace);
    assert_eq!(deep("level-8", 7), Proof::NoPlace);
    assert_eq!(deep("level-9", 8), Proof::Nothing);
}

#[test]
fn sixty_four_elements_of_a_level_are_asked_and_no_more() {
    // `first` elements at the corner of the window, then the two.
    let wide = |test: &str, first: usize| {
        let paths = (0..first).map(|nth| kept(format!("/item{nth}")));
        let mut children: Vec<&'static str> = paths.collect();
        let mut things: Vec<Thing> = children
            .iter()
            .map(|path| thing(path, "", (0, 0, 20, 10), &[]))
            .collect();
        children.extend(["/one", "/two"]);
        things.push(thing("/main", "Sample", (0, 0, 200, 120), children.leak()));
        things.extend(pair());
        let fake = gtk4(test, things);
        placeless(&mut open(&fake), &node("/main")).expect("the app answers")
    };
    assert_eq!(wide("width-64", 62), Proof::NoPlace);
    // The second of the two is the 65th.
    assert_eq!(wide("width-65", 63), Proof::One);
    assert_eq!(wide("width-66", 64), Proof::Nothing);
}
