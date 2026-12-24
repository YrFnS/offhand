//! The two looks at a point, against apps that answer as Chromium and as
//! WebKitGTK 2.54 did on X11.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use offhand_core::platform::RawElement;
use zbus::{ObjectPath, Variant};

use crate::bus::Bus;
use crate::bus_tests::{Fake, LIMIT, back, member};
use crate::point_look::look;
use crate::tree_tests::{APP, SHOWN, Thing, node, says};

const NOTHING: &str = "/org/a11y/atspi/null";

/// An element that the app says is of another app.
const FOREIGN: &str = "/foreign";

const PICTURE: u32 = 27;
const BUTTON: u32 = 43;
const TEXT: u32 = 73;
const SECTION: u32 = 85;
const LINK: u32 = 88;

/// A window with a page in it, where "Next" and "Pay now" show at one place.
/// `holder` is the role and the name of what the page is in.
fn page(holder: (u32, &'static str), view: &'static [&'static str]) -> Vec<Thing> {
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
    vec![
        thing("/frame", 23, "shop", &["/view"]),
        thing("/view", holder.0, holder.1, view),
        Thing {
            states: 1 << 8, // enabled, and not that it shows
            ..thing("/page", 49, "", &["/form"])
        },
        thing("/form", 85, "", &["/next", "/pay"]),
        thing("/next", 43, "Next", &[]),
        thing("/pay", 43, "Pay now", &[]),
    ]
}

/// An app that names at a point of an element what `at` says of it and of how
/// often the app was asked about that one before.
fn app(test: &str, things: Vec<Thing>, at: fn(&str, usize) -> &'static str) -> Fake {
    let asked = AtomicUsize::new(0);
    Fake::start(test, move |call| {
        let header = call.header();
        let path = header.path()?.as_str();
        let property = call.body().deserialize::<(String, String)>();
        if property.is_ok_and(|(_, asked)| asked == "Parent") {
            let holder = things.iter().find(|thing| thing.children.contains(&path))?;
            let holder = (APP, ObjectPath::try_from(holder.path).ok()?);
            return back(call, &Variant::from(holder));
        }
        if member(call) != "GetAccessibleAtPoint" {
            return says(&things, call);
        }
        let before = match path {
            "/frame" => asked.fetch_add(1, Ordering::Relaxed),
            _ => 0,
        };
        let there = at(path, before);
        let whose = if there == FOREIGN { ":1.99" } else { APP };
        back(call, &(whose, ObjectPath::try_from(there).ok()?))
    })
}

/// The name each look finds, the strict one first, and how long it paused.
fn looks(fake: &Fake) -> [(Option<String>, Duration); 2] {
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus opens");
    [false, true].map(|said| {
        let mut slept = Duration::ZERO;
        let pause = |time| slept = time;
        let found = look(&mut bus, &node("/frame"), (20, 20), LIMIT, said, pause);
        let mut found = found.expect("a look").into_iter();
        (found.next().map(|one| one.name), slept)
    })
}

#[test]
fn chromium_is_taken_at_its_word_and_asked_twice_for_the_second_press_alone() {
    // Asked once by the strict look, and then it still knows "Next" once more.
    let at = |path: &str, before: usize| match (path, before) {
        ("/frame", 0 | 1) => "/next",
        ("/frame", _) => "/pay",
        _ => NOTHING,
    };
    let fake = app("look-chromium", page((39, ""), &["/page"]), at);
    let pay = Some("Pay now".to_owned());
    let expected = [(None, Duration::ZERO), (pay, Duration::from_millis(100))];
    assert_eq!(looks(&fake), expected);
}

#[test]
fn the_page_of_a_webkitgtk_view_is_seen_for_the_second_press_alone() {
    let at = |path: &str, _: usize| match path {
        "/frame" => "/view",
        "/page" => "/pay",
        _ => NOTHING,
    };
    let holder = |holder, view| {
        let fake = app("look-webkit", page(holder, view), at);
        let [strict, said] = looks(&fake).map(|(name, _)| name);
        (strict.unwrap_or_default(), said.unwrap_or_default())
    };
    let view: fn(&str) -> (String, String) = |said| (String::new(), said.to_owned());
    assert_eq!(holder((20, ""), &["/page"]), view("Pay now"));
    // One with a name says itself what it is, and of two the app must say.
    let named = ("Delete".to_owned(), "Delete".to_owned());
    assert_eq!(holder((20, "Delete"), &["/page"]), named);
    assert_eq!(holder((20, ""), &["/page", "/form"]), view(""));
    // Nor does a panel its child does not fill, which the strict look steps by.
    let mut things = page((39, ""), &["/page"]);
    things[1].extents = (0, 0, 200, 200);
    let [strict, said] = looks(&app("look-panel", things, at)).map(|(name, _)| name);
    let all = (strict.as_deref(), said.as_deref());
    assert_eq!(all, (Some(""), Some("Pay now")));
}

/// The names the looks give, the strict one first, where each of `line` is
/// around the next and the last is at the point.
fn around(line: &[(u32, &'static str)]) -> [Vec<String>; 2] {
    const PATHS: [&str; 8] = ["/1", "/2", "/3", "/4", "/5", "/6", "/7", "/8"];
    let first = PATHS.len() - line.len();
    let mut things = page((39, ""), &["/page"]);
    things.truncate(3);
    things[2].children = &PATHS[first..=first];
    for (at, (role, name)) in line.iter().enumerate() {
        things.push(Thing {
            path: PATHS[first + at],
            role: *role,
            name,
            children: PATHS
                .get(first + at + 1..first + at + 2)
                .unwrap_or_default(),
            ..page((39, ""), &[]).swap_remove(1)
        });
    }
    let at = |path: &str, _: usize| if path == "/frame" { "/8" } else { NOTHING };
    let fake = app("look-around", things, at);
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus opens");
    [false, true].map(|said| {
        let found = look(&mut bus, &node("/frame"), (20, 20), LIMIT, said, |_| ());
        let found = found.expect("a look").into_iter();
        found.map(|one| one.name).collect()
    })
}

#[test]
fn a_part_is_judged_by_all_that_is_around_it_and_has_a_name() {
    let said = |line: &[(u32, &'static str)]| around(line)[1].join(", ");
    assert_eq!(
        said(&[(LINK, "Pay now"), (PICTURE, "Visa")]),
        "Visa, Pay now"
    );
    // However far around it, with and without names between them.
    let far = [
        (LINK, "Pay now"),
        (SECTION, ""),
        (SECTION, "Card"),
        (TEXT, "Visa"),
    ];
    assert_eq!(said(&far), "Visa, Card, Pay now");
    let far = [(LINK, "Pay now"), (SECTION, ""), (SECTION, ""), (TEXT, "")];
    assert_eq!(said(&far), ", Pay now");
    let two = [(LINK, "Pay now"), (BUTTON, "Next"), (TEXT, "")];
    assert_eq!(said(&two), ", Next, Pay now");
    assert_eq!(said(&[(SECTION, "Card"), (TEXT, "")]), ", Card");
    assert_eq!(said(&[(SECTION, "Card"), (TEXT, "Visa")]), "Visa, Card");
    let mut deep = [(SECTION, ""); 8];
    (deep[0], deep[7]) = ((LINK, "Pay now"), (TEXT, "Visa"));
    assert_eq!(said(&deep), "Visa, Pay now");
    // Nothing past a dialog or the page.
    let dialog = [(LINK, "Pay now"), (16, "Question"), (TEXT, "Visa")];
    assert_eq!(said(&dialog), "Visa");
    assert_eq!(
        said(&[(LINK, "Pay now"), (95, "Shop"), (TEXT, "Visa")]),
        "Visa"
    );
    assert_eq!(said(&[(LINK, "Pay now"), (95, "Shop")]), "Shop");
}

#[test]
fn the_strict_look_gives_the_one_element_alone() {
    let mut things = page((39, ""), &["/form"]);
    things.retain(|one| one.path != "/page");
    things[2].name = "Delete";
    things[2].role = 88;
    let at = |path: &str, _: usize| match path {
        "/frame" => "/view",
        "/view" => "/form",
        "/form" => "/next",
        _ => NOTHING,
    };
    let fake = app("look-alone", things, at);
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus opens");
    let mut names = |said| {
        let found = look(&mut bus, &node("/frame"), (20, 20), LIMIT, said, |_| ());
        let found = found.expect("a look").into_iter();
        found.map(|one| one.name).collect::<Vec<_>>()
    };
    assert_eq!(names(false), ["Next"]);
    assert_eq!(names(true), ["Next", "Delete"]);
}

#[test]
fn the_strict_look_wants_every_element_of_the_line_to_show() {
    let at = |path: &str, _: usize| match path {
        "/frame" => "/view",
        "/view" => "/page",
        "/page" => "/form",
        "/form" => "/pay",
        _ => NOTHING,
    };
    let fake = app("look-hidden", page((39, ""), &["/page"]), at);
    let [strict, said] = looks(&fake).map(|(name, _)| name);
    assert_eq!((strict, said), (None, Some("Pay now".to_owned())));
}

#[test]
fn an_element_of_another_app_is_no_answer() {
    let mut things = page((39, ""), &["/page"]);
    things[3].children = &[FOREIGN];
    things[5].path = FOREIGN;
    let at = |path: &str, _: usize| if path == "/frame" { FOREIGN } else { NOTHING };
    let [strict, said] = looks(&app("look-foreign", things, at)).map(|(name, _)| name);
    assert_eq!((strict, said), (None, None));
}

#[test]
fn what_is_around_is_the_same_element_at_the_next_look() {
    let at = |path: &str, _: usize| if path == "/frame" { "/pay" } else { NOTHING };
    let mut things = page((39, ""), &["/page"]);
    things[3].name = "Card";
    let mut bus = Bus::open(&app("look-identity", things, at).door(), LIMIT);
    let bus = bus.as_mut().expect("the bus opens");
    let found = look(bus, &node("/frame"), (20, 20), LIMIT, true, |_| ()).expect("a look");
    let card = RawElement::identity_of(&node("/form"));
    assert_eq!(found[1].name, "Card");
    assert_eq!(found[1].identity, Some(card));
}
