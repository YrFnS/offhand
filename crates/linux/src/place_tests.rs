//! Where the elements of a window show whose app leaves the height of its
//! menu bar out of their places, against an app that answers as
//! LibreOffice 26.8 did on GTK 3.24.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Bounds;
use offhand_core::platform::{ElementHandle, RawElement};
use zbus::{ObjectPath, Variant};

use crate::atspi::Node;
use crate::bus::Bus;
use crate::bus_tests::{Fake, LIMIT, back, member};
use crate::pane::{Place, moved};
use crate::point_element::{descend, next};
use crate::tree::{Kept, read_chain, read_one, read_tree};
use crate::tree_tests::{APP, SHOWN, Thing, app, flat, node, says};

const ROOT_PANE: u32 = 46;
/// The panel below the menu bar, which the root pane fills.
const PANEL: Place = (0, 46, 1400, 954);
/// The elements that are LibreOffice's own.
const OWN: [&str; 5] = ["/Root", "/Tools", "/Find", "/Hold", "/Sheet"];

/// The window. A name says which element it is; `Find` and `Hold` are
/// LibreOffice's own, and `Box`, with what is in it, is GTK's. `Hold` has
/// no name in the app.
fn things() -> Vec<Thing> {
    let thing = |path, role, extents, children| Thing {
        path,
        role,
        name: if path == "/Hold" { "" } else { &path[1..] },
        states: SHOWN,
        offers: &["Component"],
        extents,
        children,
        ..Thing::default()
    };
    vec![
        thing("/frame", 23, (0, 0, 1400, 1000), &["/Panel"]),
        thing("/Panel", 39, PANEL, &["/Root"]),
        thing(
            "/Root",
            ROOT_PANE,
            (0, 19, 1400, 954),
            &["/Tools", "/Sheet"],
        ),
        thing("/Tools", 63, (0, 19, 1254, 78), &["/Find", "/Hold"]),
        thing("/Find", 43, (506, 21, 33, 35), &[]),
        thing("/Hold", 39, (4, 60, 212, 34), &["/Box"]),
        thing("/Box", 39, (4, 87, 212, 34), &["/Font"]),
        thing("/Font", 61, (4, 87, 176, 34), &[]),
        Thing {
            states: SHOWN | 1 << 31, // it manages its descendants
            offers: &["Component", "Table"],
            ..thing("/Sheet", 55, (48, 161, 1279, 749), &[])
        },
    ]
}

/// How the app gives its own places.
#[derive(Default)]
struct Gives {
    /// Right, as from the first move of the pointer over its window.
    right: AtomicBool,
    /// Right and wrong by turns, each time its root pane's is asked for.
    turns: AtomicBool,
}

/// The app. It names the element at a point by the places it gives, and
/// does not answer when asked for a point outside the element asked. Of
/// `Hold` it names nothing.
fn office(test: &str, gives: &Arc<Gives>) -> Fake {
    let gives = Arc::clone(gives);
    Fake::start(test, move |call| {
        let mut things = things();
        let own = |thing: &&mut Thing| OWN.contains(&thing.path);
        let of_root = call.header().path()?.as_str() == "/Root";
        if of_root && member(call) == "GetExtents" && gives.turns.load(Ordering::Relaxed) {
            gives.right.fetch_xor(true, Ordering::Relaxed);
        }
        if gives.right.load(Ordering::Relaxed) {
            things
                .iter_mut()
                .filter(own)
                .for_each(|thing| thing.extents.1 += 27);
        }
        let header = call.header();
        let path = header.path()?.as_str();
        let name = |path: &str| back(call, &(APP, ObjectPath::try_from(path).ok()?));
        let at = |path: &str| things.iter().find(|thing| thing.path == path);
        let property = call.body().deserialize::<(String, String)>();
        match (member(call).as_str(), property) {
            ("GetAccessibleAtPoint", _) => {
                let (x, y, _) = call.body().deserialize::<(i32, i32, u32)>().ok()?;
                let holds = |path: &str| {
                    let (left, top, width, height) = at(path).expect("a thing").extents;
                    (left..left + width).contains(&x) && (top..top + height).contains(&y)
                };
                if !holds(path) {
                    return None;
                }
                let child = at(path)?.children.iter().find(|child| holds(child));
                let child = child.filter(|_| path != "/Hold");
                name(child.copied().unwrap_or("/org/a11y/atspi/null"))
            }
            ("Get", Ok((_, asked))) if asked == "ChildCount" && path == "/Sheet" => {
                back(call, &Variant::from(3000))
            }
            ("Get", Ok((_, asked))) if asked == "Parent" => {
                let holder = things.iter().find(|thing| thing.children.contains(&path))?;
                let holder = (APP, ObjectPath::try_from(holder.path).ok()?);
                back(call, &Variant::from(holder))
            }
            _ => says(&things, call),
        }
    })
}

/// The left and the top of an element.
fn corner(one: &RawElement) -> (i32, i32) {
    one.bounds.map(|at| (at.x, at.y)).expect("it has a place")
}

/// What the tests call an element: by its name, and `Hold` that has none.
fn called(one: &RawElement) -> String {
    let name = if one.name.is_empty() {
        "Hold"
    } else {
        &one.name
    };
    name.to_owned()
}

/// Where each element of the window shows.
const SHOWS: [(&str, (i32, i32)); 9] = [
    ("frame", (0, 0)),
    ("Panel", (0, 46)),
    ("Root", (0, 46)),
    ("Tools", (0, 46)),
    ("Find", (506, 48)),
    ("Hold", (4, 87)),
    // GTK's own places leave nothing out.
    ("Box", (4, 87)),
    ("Font", (4, 87)),
    ("Sheet", (48, 188)),
];

/// Reads the window of the app on `fake`, and what is kept of each element.
fn window(fake: &Fake) -> Vec<Kept> {
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus opens");
    let (tree, kept) = read_tree(&mut bus, node("/frame"), 5000, &mut 0).expect("the tree");
    let all: Vec<_> = flat(&tree)
        .into_iter()
        .map(|one| (called(one), corner(one)))
        .collect();
    assert_eq!(all, SHOWS.map(|(name, at)| (name.to_owned(), at)));
    kept
}

#[test]
fn places_that_leave_the_menu_bar_out_are_put_right_and_right_ones_are_kept() {
    let gives = Arc::<Gives>::default();
    let fake = office("office", &gives);
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus opens");
    let mut again = |kept: &Kept| {
        let one = read_one(&mut bus, kept, ElementHandle(0))?;
        Ok::<_, Error>((called(&one), corner(&one)))
    };
    let kept = window(&fake);
    // Each is there when it is read again, also once its app gives its own
    // places right.
    for turn in [false, true] {
        gives.right.store(turn, Ordering::Relaxed);
        for kept in &kept {
            let named = |(name, _): &&(&str, _)| *name == &kept.node.path[1..];
            let (name, at) = *SHOWS.iter().find(named).expect("it is listed");
            assert_eq!(again(kept), Ok((name.to_owned(), at)), "right: {turn}");
        }
    }
    // The app begins to give its own wrong, after a snapshot in which
    // nothing told them from GTK's.
    let kept = window(&fake);
    gives.right.store(false, Ordering::Relaxed);
    for kept in &kept[2..] {
        assert_eq!(again(kept).expect_err("no place").code, ErrorCode::StaleRef);
    }
    // It changes while an element below the root pane is read.
    let kept = window(&fake);
    gives.turns.store(true, Ordering::Relaxed);
    for kept in &kept[3..5] {
        assert_eq!(again(kept).expect_err("no place").code, ErrorCode::StaleRef);
    }
}

#[test]
fn the_element_at_a_point_is_the_one_that_shows_there() {
    let fake = office("office-point", &Arc::default());
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus opens");
    // The first is below where its app says the button ends, and the last
    // is in the GTK part of a panel that names nothing at a point.
    for (at, name) in [
        ((520, 80), "Find"),
        ((300, 60), "Tools"),
        ((60, 100), "Font"),
    ] {
        let mut by = (0, 0);
        let line = descend(&node("/frame"), LIMIT, |one| {
            next(&mut bus, one, at, &mut by)
        });
        let line: Vec<Node> = line.expect("a walk").expect("a line");
        let (one, places) = read_chain(&mut bus, line, ElementHandle(0)).expect("the line");
        assert_eq!(one.name, name);
        let holds = |place: &Option<Bounds>| crate::point_element::holds(*place, at.0, at.1);
        assert!(places.iter().all(holds), "{places:?}");
    }
}

#[test]
fn a_press_is_judged_by_an_element_with_a_name_and_not_by_a_part_without_one() {
    let thing = |path, role, name, children| Thing {
        path,
        role,
        name,
        states: SHOWN,
        offers: &["Component"],
        extents: (10, 10, 80, 30),
        children,
        ..Thing::default()
    };
    // The app names nothing at a point of an element that one other fills:
    // a panel, one with a name, a button and a frame.
    for (role, name, goes_on) in [
        (39, "", true),
        (39, "Delete", false),
        (43, "", false),
        (23, "", false),
    ] {
        let things = vec![
            thing("/it", role, name, &["/part"]),
            thing("/part", 39, "", &[]),
        ];
        let fake = app("filled", things);
        let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus opens");
        let found = next(&mut bus, &node("/it"), (20, 20), &mut (0, 0)).expect("an answer");
        assert_eq!(found.is_some(), goes_on, "role {role}, {name:?}");
    }
}

#[test]
fn a_place_is_moved_only_by_a_root_pane_that_fills_its_holder() {
    let root = (0, 19, 1400, 954);
    assert_eq!(moved(ROOT_PANE, root, PANEL, (0, 0)), (0, 27));
    // Another size, and another role: a web page may put them anywhere.
    assert_eq!(moved(ROOT_PANE, (0, 19, 1400, 900), PANEL, (0, 0)), (0, 0));
    assert_eq!(moved(39, root, PANEL, (0, 0)), (0, 0));
    // What is below keeps the move, until its own word is where it shows.
    assert_eq!(moved(39, (4, 60, 212, 34), root, (0, 27)), (0, 27));
    let holder = (4, 87, 212, 34);
    assert_eq!(moved(39, holder, holder, (0, 27)), (0, 0));
    // Nothing an app says ends in a crash.
    let odd = moved(ROOT_PANE, (i32::MIN, 0, 1, 1), (i32::MAX, 0, 1, 1), (0, 0));
    assert_eq!(odd, (i32::MAX, 0));
}
