//! The two looks at a point, against apps that answer as Chromium and as
//! WebKitGTK 2.54 did on X11.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use zbus::{ObjectPath, Variant};

use crate::bus::Bus;
use crate::bus_tests::{Fake, LIMIT, back, member};
use crate::point_look::look;
use crate::tree_tests::{APP, SHOWN, Thing, node, says};

const NOTHING: &str = "/org/a11y/atspi/null";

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
        back(call, &(APP, ObjectPath::try_from(at(path, before)).ok()?))
    })
}

/// The name each look finds, the strict one first, and how long it paused.
fn looks(fake: &Fake) -> [(Option<String>, Duration); 2] {
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus opens");
    [false, true].map(|said| {
        let mut slept = Duration::ZERO;
        let pause = |time| slept = time;
        let found = look(&mut bus, &node("/frame"), (20, 20), LIMIT, said, pause);
        (found.expect("a look").map(|one| one.name), slept)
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
    assert_eq!(holder((39, ""), &["/page"]).1, "Pay now");
}

#[test]
fn a_part_with_no_name_is_judged_by_the_link_around_it() {
    let at = |path: &str, _: usize| match path {
        "/frame" => "/text",
        _ => NOTHING,
    };
    let said = |link: (u32, &'static str)| {
        let mut things = page((39, ""), &["/page"]);
        things.retain(|one| one.path != "/pay");
        let part = |path, (role, name), children| Thing {
            path,
            role,
            name,
            children,
            ..page((39, ""), &[]).swap_remove(1)
        };
        things.push(part("/pay", link, &["/text"]));
        things.push(part("/text", (73, ""), &[]));
        looks(&app("look-part", things, at))[1].0.clone()
    };
    assert_eq!(said((88, "Pay now")), Some("Pay now".to_owned()));
    // Nothing around it has a name, up to the page.
    assert_eq!(said((85, "")), Some(String::new()));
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
