//! The read of a tree, against an app that says what `gtk3-widget-factory`
//! (GTK 3.24, at-spi2-core 2.60) said of its elements: the roles, the
//! states and the interfaces here are as they were recorded from it.

use std::sync::Arc;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::{Bounds, Role};
use offhand_core::platform::RawElement;
use zbus::Variant;
use zbus::message::Message;
use zbus::wire::ObjectPath;

use crate::atspi::Node;
use crate::bus::{Bus, DAEMON};
use crate::bus_tests::{Fake, LIMIT, back, ended, member, refuse};
use crate::gone::APP_GONE;
use crate::tree::read_tree;

/// The name the fake bus gives every connection, an app's too.
pub(crate) const APP: &str = ":1.7";

/// The process the fake bus says holds every connection.
pub(crate) const PROCESS: u32 = 4242;

/// The states as GTK 3 sent them, the low half and the high one.
pub(crate) const SHOWN: u64 = 1_124_075_776; // enabled, focusable, sensitive, showing, visible
const SHOWN_MIXED: u64 = 1_124_075_520 | 1 << 32; // sensitive, not enabled
const GREYED_CHECKED: u64 = 1_107_298_320; // neither sensitive nor enabled
const HIDDEN: u64 = 1_090_521_344; // visible, not showing: on another page
const FRAME: u64 = 1_126_170_882;
pub(crate) const ENTRY: u64 = 1_191_192_960; // editable, single line, shown
const TABLE: u64 = SHOWN | 1 << 31; // manages its descendants

const NOWHERE: (i32, i32, i32, i32) = (i32::MIN, i32::MIN, 1, 1);

/// One element of an app, as it answers.
#[derive(Clone, Default)]
pub(crate) struct Thing {
    pub(crate) path: &'static str,
    pub(crate) role: u32,
    pub(crate) name: &'static str,
    pub(crate) states: u64,
    /// The last word of each interface it offers beside Accessible.
    pub(crate) offers: &'static [&'static str],
    /// The name of each of its actions, which `GetName` gives, if it
    /// offers Action.
    pub(crate) actions: &'static [&'static str],
    pub(crate) extents: (i32, i32, i32, i32),
    pub(crate) children: &'static [&'static str],
    /// What `GetText` gives.
    pub(crate) text: &'static str,
    /// What `CurrentValue` holds.
    pub(crate) value: f64,
    /// It never answers.
    pub(crate) hangs: bool,
}

/// What an app made of `things` says to `call`. The registry lists the
/// app once, and the bus says `PROCESS` holds every connection.
pub(crate) fn says(things: &[Thing], call: &Message) -> Option<Message> {
    let header = call.header();
    let path = header.path()?.as_str();
    let listed = |paths: &[&str]| {
        let paths = paths.iter().map(|path| ObjectPath::try_from(*path));
        let paths: Vec<ObjectPath<'_>> = paths.collect::<Result<_, _>>().ok()?;
        let listed: Vec<(&str, ObjectPath<'_>)> =
            paths.into_iter().map(|path| (APP, path)).collect();
        back(call, &listed)
    };
    let asked = member(call);
    if asked == "GetConnectionUnixProcessID" {
        return back(call, &PROCESS);
    }
    // Who holds the registry's name is the fake bus's to say.
    if asked == "GetNameOwner" {
        return None;
    }
    if header.destination()?.as_str() == "org.a11y.atspi.Registry" {
        return listed(&["/root"]);
    }
    let Some(thing) = things.iter().find(|thing| thing.path == path) else {
        return refuse(call, "org.freedesktop.DBus.Error.UnknownObject");
    };
    if thing.hangs {
        return None;
    }
    let property = call.body().deserialize::<(String, String)>();
    let property = property.map(|(_, property)| property).unwrap_or_default();
    match (asked.as_str(), property.as_str()) {
        ("GetRole", _) => back(call, &thing.role),
        ("GetState", _) => {
            let halves = [thing.states & 0xffff_ffff, thing.states >> 32];
            back(call, &halves.map(|half| half as u32).to_vec())
        }
        ("GetInterfaces", _) => {
            let offers = ["Accessible"].iter().chain(thing.offers);
            let full = |last: &&str| format!("org.a11y.atspi.{last}");
            let offers: Vec<String> = offers.map(full).collect();
            back(call, &offers)
        }
        ("GetChildren", _) => listed(thing.children),
        ("GetExtents", _) => back(call, &(thing.extents,)),
        ("GetText", _) if thing.offers.contains(&"Text") => back(call, &thing.text),
        ("Get", "Name") => back(call, &Variant::from(thing.name)),
        ("Get", "ChildCount") => back(call, &Variant::from(thing.children.len() as i32)),
        ("Get", "CurrentValue") if thing.offers.contains(&"Value") => {
            back(call, &Variant::from(thing.value))
        }
        ("Get", "NActions") if thing.offers.contains(&"Action") => {
            back(call, &Variant::from(thing.actions.len() as i32))
        }
        ("GetName", _) if thing.offers.contains(&"Action") => {
            let index = call.body().deserialize::<i32>().ok()?;
            let named = usize::try_from(index)
                .ok()
                .and_then(|at| thing.actions.get(at));
            back(call, &named.copied().unwrap_or_default())
        }
        _ => refuse(call, "org.freedesktop.DBus.Error.UnknownMethod"),
    }
}

/// A bus with one app made of `things` on it.
pub(crate) fn app(test: &str, things: Vec<Thing>) -> Fake {
    let things = Arc::new(things);
    Fake::start(test, move |call| says(&things, call))
}

pub(crate) fn node(path: &str) -> Node {
    Node {
        app: APP.to_owned(),
        path: path.to_owned(),
    }
}

/// The tree below `/frame` of the app on `fake`, of `most` elements.
fn tree(fake: &Fake, most: usize) -> Result<RawElement, Error> {
    let mut bus = Bus::open(&fake.door(), LIMIT)?;
    read_tree(&mut bus, node("/frame"), most, &mut 1).map(|(tree, _)| tree)
}

/// Every element of `tree`, parents before children.
pub(crate) fn flat(tree: &RawElement) -> Vec<&RawElement> {
    let mut all = vec![tree];
    let mut at = 0;
    while at < all.len() {
        let children: Vec<&RawElement> = all[at].children.iter().collect();
        all.splice(at + 1..at + 1, children);
        at += 1;
    }
    all
}

const EDITS: &[&str] = &["Action", "Component", "EditableText", "Text"];
const PRESSES: &[&str] = &["Action", "Component"];
/// What GTK 3 names the one action of a check box, and of an entry.
const CLICK: &[&str] = &["click"];
const ACTIVATE: &[&str] = &["activate"];

pub(crate) fn a_window() -> Vec<Thing> {
    let thing = |path, role, name, states| Thing {
        path,
        role,
        name,
        states,
        offers: PRESSES,
        actions: CLICK,
        extents: (15, 396, 108, 21),
        ..Thing::default()
    };
    vec![
        Thing {
            children: &[
                "/box", "/mixed", "/greyed", "/entry", "/secret", "/slider", "/later",
            ],
            extents: (0, 0, 1366, 741),
            offers: &["Component"],
            ..thing("/frame", 23, "", FRAME)
        },
        thing("/box", 7, "checkbutton", SHOWN),
        thing("/mixed", 7, "checkbutton", SHOWN_MIXED),
        thing("/greyed", 7, "checkbutton", GREYED_CHECKED),
        Thing {
            offers: EDITS,
            actions: ACTIVATE,
            text: "entry",
            ..thing("/entry", 61, "", ENTRY)
        },
        Thing {
            offers: EDITS,
            actions: ACTIVATE,
            text: "hunter2",
            children: &["/secret/inside"],
            ..thing("/secret", 40, "", ENTRY)
        },
        Thing {
            offers: EDITS,
            actions: ACTIVATE,
            text: "hunter2",
            children: &["/secret/deeper"],
            ..thing("/secret/inside", 61, "", ENTRY)
        },
        Thing {
            offers: EDITS,
            actions: ACTIVATE,
            text: "hunter2",
            ..thing("/secret/deeper", 61, "", ENTRY)
        },
        Thing {
            offers: &["Component", "Value"],
            value: 50.0,
            ..thing("/slider", 51, "", SHOWN)
        },
        Thing {
            extents: NOWHERE,
            ..thing("/later", 44, "Steak", HIDDEN)
        },
    ]
}

#[test]
fn a_window_is_read_as_what_its_app_says_of_it() {
    let fake = app("read", a_window());
    let tree = tree(&fake, 100).expect("the tree is read");
    let all = flat(&tree);
    // A handle each, in the order read: a level at a time.
    let handles: Vec<u64> = all.iter().map(|one| one.handle.0).collect();
    assert_eq!(handles, [1, 2, 3, 4, 5, 6, 9, 10, 7, 8]);

    let [frame, boxed, mixed, greyed, entry, rest @ ..] = &all[..] else {
        panic!("{} elements", all.len());
    };
    let [secret, inside, deeper, slider, later] = rest else {
        panic!("{} elements", all.len());
    };
    assert_eq!((frame.role, frame.name.as_str()), (Role::Window, ""));
    let whole = Bounds {
        x: 0,
        y: 0,
        width: 1366,
        height: 741,
    };
    assert_eq!(frame.bounds, Some(whole));
    assert!(frame.state.enabled && !frame.capabilities.press);

    assert_eq!(boxed.role, Role::CheckBox);
    assert_eq!(boxed.name, "checkbutton");
    assert_eq!(boxed.state.checked, Some(false));
    assert!(boxed.state.enabled);
    assert!(boxed.capabilities.toggle && boxed.capabilities.press && boxed.capabilities.focus);
    assert_eq!(boxed.value, None);
    // Mixed is neither checked nor not, and a mixed box can still be used.
    assert_eq!((mixed.state.checked, mixed.state.enabled), (None, true));
    assert_eq!(greyed.state.checked, Some(true));
    assert!(!greyed.state.enabled);

    assert_eq!(entry.role, Role::TextField);
    assert_eq!(entry.value.as_deref(), Some("entry"));
    assert!(entry.capabilities.set_value && !entry.state.password);
    assert_eq!(slider.role, Role::Slider);
    assert_eq!(slider.value.as_deref(), Some("50"));
    assert!(slider.capabilities.set_value && !slider.capabilities.press);

    // What is on a page that is not shown is in the tree, with no place.
    assert_eq!(later.role, Role::RadioButton);
    assert_eq!(later.name, "Steak");
    assert_eq!((later.bounds, later.state.checked), (None, Some(false)));

    // A password field's value is not asked for, and neither is that of
    // what is inside it, however deep.
    for hidden in [secret, inside, deeper] {
        assert_eq!(hidden.role, Role::TextField);
        assert!(hidden.state.password && hidden.value.is_none());
    }
    let calls = fake.calls();
    assert!(calls.contains(&format!("{APP} /entry GetText")));
    let is_text = |call: &&String| call.ends_with("GetText");
    let texts = calls.iter().filter(is_text).count();
    assert_eq!(texts, 1, "{calls:#?}");
    assert!(!format!("{tree:?}").contains("hunter2"));
}

#[test]
fn the_read_stops_at_the_count_and_a_tree_that_loops_ends() {
    let fake = app("count", a_window());
    let all = tree(&fake, 4).expect("the tree is read");
    let names: Vec<u64> = flat(&all).iter().map(|one| one.handle.0).collect();
    assert_eq!(names, [1, 2, 3, 4]);
    let asked = |path: &str| fake.calls().iter().any(|call| call.contains(path));
    // What is past the count is not asked.
    assert!(asked("/greyed") && !asked("/entry"));
    let whole = tree(&fake, 10).expect("the tree is read");
    assert!(all.state.elements_unread && !whole.state.elements_unread);

    let looped = vec![
        Thing {
            path: "/frame",
            children: &["/a", "/a", "/frame"],
            ..Thing::default()
        },
        Thing {
            path: "/a",
            children: &["/frame", "/a", "/org/a11y/atspi/null", "/gone"],
            ..Thing::default()
        },
    ];
    let fake = app("loop", looped);
    let all = tree(&fake, 100).expect("the tree is read");
    // The frame, and `/a` once; the element its app does not know is left
    // out, as one that went away while the tree was read.
    assert_eq!(flat(&all).len(), 2);
    // Full, and what is left has been read already.
    assert!(!tree(&fake, 3).expect("a tree").state.elements_unread);
}

#[test]
fn a_table_is_asked_for_its_children_only_when_they_fit() {
    let table = |children| {
        vec![
            Thing {
                path: "/frame",
                states: TABLE,
                children,
                ..Thing::default()
            },
            Thing {
                path: "/cell",
                ..Thing::default()
            },
        ]
    };
    let fake = app("table", table(&["/cell"]));
    assert_eq!(flat(&tree(&fake, 2).expect("a tree")).len(), 2);
    let listed = format!("{APP} /frame GetChildren");
    assert!(fake.calls().contains(&listed));

    // One more cell than fits, and the app is not asked to list any.
    let fake = app("large", table(&["/cell", "/cell"]));
    let large = tree(&fake, 2).expect("a tree");
    assert!(flat(&large).len() == 1 && large.state.elements_unread);
    assert!(!fake.calls().contains(&listed));
    let counted = format!("{APP} /frame Get ChildCount");
    assert!(fake.calls().contains(&counted));
}

#[test]
fn an_app_that_stops_answering_ends_the_read_at_the_limit() {
    let mut things = a_window();
    things[4].hangs = true;
    let fake = app("hangs", things);
    let (read, took) = ended(move || tree(&fake, 100).map(drop));
    let failed = read.expect_err("one element never answers");
    assert_eq!(failed.code, ErrorCode::Io);
    let silent = "no answer within 200 ms (limits.request_millis)";
    assert!(failed.message.contains(silent), "{}", failed.message);
    assert!(took >= LIMIT && took < LIMIT * 10, "{took:?}");
}

#[test]
fn an_app_that_goes_away_ends_the_read_and_an_element_that_does_is_left_out() {
    // The bus answers for the app once it is gone, here from `/entry` on.
    for name in APP_GONE {
        let things = Arc::new(a_window());
        let fake = Fake::start("left", move |call| {
            let header = call.header();
            if header.path()?.as_str() != "/entry" {
                return says(&things, call);
            }
            let gone = Message::error(&header, name).sender(DAEMON);
            gone.build(&"no such connection").ok()
        });
        let failed = tree(&fake, 100).expect_err("a part of a window is no window");
        assert_eq!(failed.code, ErrorCode::Io, "{name}");
        let said = &failed.message;
        assert!(said.contains("app went away while"), "{name}: {said}");
    }

    // The app answers, and knows `/entry` no longer: the rest is the tree.
    let mut things = a_window();
    things.remove(4);
    let fake = app("closed", things);
    let all = tree(&fake, 100).expect("the tree is read");
    let all = flat(&all);
    assert_eq!(all.len(), 9);
    let entry = |one: &&RawElement| one.value.as_deref() == Some("entry");
    assert!(!all.iter().any(entry));
}

#[test]
fn a_frame_its_app_no_longer_knows_is_a_stale_reference() {
    let fake = app("gone", Vec::new());
    let failed = tree(&fake, 100).expect_err("no such frame");
    assert_eq!(failed.code, ErrorCode::StaleRef);
}
