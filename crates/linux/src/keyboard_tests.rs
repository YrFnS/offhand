//! Who has the keyboard where more than one element says so, and giving it
//! to another, against an app that answers as in `tree_tests`.

use std::process;
use std::sync::Mutex;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{ElementHandle, RawElement};
use zbus::Variant;
use zbus::wire::ObjectPath;

use crate::act_tests::asks_parent;
use crate::bus::Bus;
use crate::bus_tests::{Fake, LIMIT, back, member};
use crate::keyboard::{give, read_focused};
use crate::tree::Kept;
use crate::tree_tests::{APP, SHOWN, Thing, app, node, says};

const FOCUSED: u64 = 1 << 12;
const PASSWORD: u32 = 40;
const PAGE: u32 = 95;
const FIELD: u32 = 79;
const GROUP: u32 = 39;

type Extents = (i32, i32, i32, i32);
const PLACE: Extents = (181, 272, 77, 20);

fn thing(
    path: &'static str,
    (role, name): (u32, &'static str),
    states: u64,
    children: &'static [&'static str],
) -> Thing {
    Thing {
        path,
        role,
        name,
        states: SHOWN | states,
        offers: &["Action", "Component", "Text"],
        children,
        extents: PLACE,
        ..Thing::default()
    }
}

/// An app of this process with one frame at `place`: a page with a password
/// field, and an address bar, which is further from the frame than the
/// field is and has the keyboard. The field says that it has it all the
/// same, as Chromium's do. Told to give the field the keyboard, the app
/// answers that it did, and has done it once the bar was asked `late`
/// times more, or never.
pub(crate) fn browser(test: &str, place: Extents, late: Option<u32>) -> Fake {
    let mut things = [
        thing("/root", (75, ""), 0, &["/frame"]),
        thing("/frame", (23, ""), 0, &["/page", "/tools"]),
        thing("/page", (PAGE, "Shop"), 0, &["/secret"]),
        thing("/secret", (PASSWORD, "Password"), FOCUSED, &[]),
        thing("/tools", (GROUP, ""), 0, &["/box"]),
        thing("/box", (GROUP, ""), 0, &["/bar"]),
        thing("/bar", (FIELD, "Address"), 0, &[]),
    ];
    for one in &mut things {
        one.extents = place;
    }
    // How often the bar was asked since it was to give the keyboard up.
    let asked = Mutex::new(None);
    Fake::start(test, move |call| {
        let path = call.header().path()?.as_str().to_owned();
        let mut asked = asked.lock().ok()?;
        match (member(call).as_str(), path.as_str()) {
            ("GetConnectionUnixProcessID", _) => back(call, &process::id()),
            ("GrabFocus", "/secret") => {
                *asked = Some(0);
                back(call, &true)
            }
            ("GetState", "/bar") => {
                let gone = asked.zip(late).is_some_and(|(asked, late)| asked >= late);
                *asked = asked.map(|asked: u32| asked + 1);
                let states = SHOWN | if gone { 0 } else { FOCUSED };
                back(call, &vec![states as u32, (states >> 32) as u32])
            }
            _ => says(&things, call),
        }
    })
}

fn focused(fake: &Fake) -> Result<Option<RawElement>, Error> {
    let mut bus = Bus::open(&fake.door(), LIMIT)?;
    read_focused(&mut bus, node("/frame"), 100, ElementHandle(0))
}

/// What `focus` on the element at `path` of the active window comes to, and
/// how often the app was told to give it the keyboard.
fn focus(fake: &Fake, path: &str) -> (Result<(), Error>, usize) {
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus");
    let given = give(
        &mut bus,
        (&node("/frame"), 100),
        &Kept::new(node(path)),
        true,
    );
    let calls = fake.calls();
    let told = calls.iter().filter(|call| call.ends_with("GrabFocus"));
    (given, told.count())
}

#[test]
fn a_field_of_a_page_is_not_believed_while_the_address_bar_has_the_keyboard() {
    let fake = browser("keyboard-bar", PLACE, Some(3));
    let found = focused(&fake).expect("the window").expect("the bar");
    assert!(found.name == "Address" && !found.state.password);

    // The app has done it a moment after it answered.
    let (given, told) = focus(&fake, "/secret");
    given.expect("the field takes the keyboard");
    assert_eq!(told, 1);
    let found = focused(&fake).expect("the window").expect("the field");
    assert!(found.name == "Password" && found.state.password);

    // GTK selects the text of a field it gives the keyboard, which what is
    // typed next would replace: one that has it is let be.
    assert_eq!(focus(&fake, "/secret"), (Ok(()), 1));
}

#[test]
fn a_field_that_does_not_get_the_keyboard_is_not_told_as_done() {
    let fake = browser("keyboard-deaf", PLACE, None);
    let (given, told) = focus(&fake, "/secret");
    let failed = given.expect_err("the bar has it still");
    assert_eq!((failed.code, told), (ErrorCode::Refused, 1));
    assert!(failed.message.contains("does not have it"), "{failed}");

    // Nobody says that they have it, before or after.
    let things = vec![
        thing("/frame", (23, ""), 0, &["/entry"]),
        thing("/entry", (FIELD, "Notes"), 0, &[]),
    ];
    let fake = Fake::start("keyboard-nobody", move |call| match member(call).as_str() {
        "GrabFocus" => back(call, &true),
        _ => says(&things, call),
    });
    let (given, told) = focus(&fake, "/entry");
    let failed = given.expect_err("nothing shows that it has it");
    assert_eq!((failed.code, told), (ErrorCode::Refused, 1));
}

#[test]
fn of_several_that_say_so_with_nothing_to_tell_them_apart_none_is_given() {
    let pages = vec![
        thing("/frame", (23, ""), 0, &["/shop", "/tools"]),
        thing("/shop", (PAGE, "Shop"), 0, &["/notes"]),
        thing("/notes", (FIELD, "Notes"), FOCUSED, &[]),
        // A page beside it, as the developer tools are, one level further in.
        thing("/tools", (PAGE, "Tools"), 0, &["/box"]),
        thing("/box", (GROUP, ""), 0, &["/secret"]),
        thing("/secret", (PASSWORD, "Password"), FOCUSED, &[]),
    ];
    let fields = vec![
        thing("/frame", (23, ""), 0, &["/notes", "/secret"]),
        thing("/notes", (FIELD, "Notes"), FOCUSED, &[]),
        thing("/secret", (PASSWORD, "Password"), FOCUSED, &[]),
    ];
    for (test, things) in [("keyboard-pages", pages), ("keyboard-fields", fields)] {
        let failed = focused(&app(test, things)).expect_err(test);
        assert_eq!(failed.code, ErrorCode::Refused, "{test}: {failed}");
    }
}

/// A window with a list, a row in it and a part of the row, whose states
/// are the ones given. The app answers that it gave the keyboard and
/// changes nothing.
fn rows(test: &str, [list, row, part]: [u64; 3]) -> Fake {
    let things = [
        thing("/frame", (23, ""), 0, &["/list"]),
        thing("/list", (31, "List"), list, &["/row"]),
        thing("/row", (32, "Row"), row, &["/part"]),
        thing("/part", (FIELD, "Part"), part, &[]),
    ];
    Fake::start(test, move |call| {
        let parent = match call.header().path()?.as_str() {
            "/part" => "/row",
            "/row" => "/list",
            "/list" => "/frame",
            _ => "/org/a11y/atspi/null",
        };
        match member(call).as_str() {
            "GrabFocus" => back(call, &true),
            "Get" if asks_parent(call) => {
                let parent = ObjectPath::try_from(parent).ok()?;
                back(call, &Variant::from((APP, parent)))
            }
            _ => says(&things, call),
        }
    })
}

#[test]
fn a_row_has_the_keyboard_along_with_its_list_and_an_element_with_a_part_of_it() {
    // The list says so too, and the row has it already.
    let along = rows("keyboard-row", [FOCUSED, FOCUSED, 0]);
    assert_eq!(focus(&along, "/row"), (Ok(()), 0));
    // The field of a date gives it to the day in it, from whatever part
    // had it.
    let part = rows("keyboard-part", [0, 0, FOCUSED]);
    assert_eq!(focus(&part, "/row"), (Ok(()), 1));
    // The list has it, and does not say that the row does.
    let list = rows("keyboard-list", [FOCUSED, 0, 0]);
    let (given, told) = focus(&list, "/row");
    let failed = given.expect_err("the row does not say so");
    assert_eq!((failed.code, told), (ErrorCode::Refused, 1));
}

/// A WebKitGTK view: the pane, its page and, with `button` and `field`, one
/// element of the page each say what they are given.
fn view(test: &str, [page, button, field]: [u64; 3]) -> Fake {
    app(
        test,
        vec![
            thing("/frame", (23, ""), 0, &["/box"]),
            thing("/box", (GROUP, ""), 0, &["/pane"]),
            thing("/pane", (49, ""), FOCUSED, &["/page"]),
            thing("/page", (PAGE, "Shop"), page, &["/form", "/secret"]),
            thing("/form", (GROUP, ""), 0, &["/pay"]),
            thing("/pay", (43, "Pay now"), button, &[]),
            thing("/secret", (PASSWORD, "Password"), field, &[]),
        ],
    )
}

#[test]
fn in_a_webkitgtk_view_the_innermost_that_says_so_has_the_keyboard() {
    for (test, says, name) in [
        ("keyboard-kit-button", [FOCUSED, FOCUSED, 0], "Pay now"),
        ("keyboard-kit-field", [FOCUSED, 0, FOCUSED], "Password"),
        ("keyboard-kit-part", [0, FOCUSED, 0], "Pay now"),
        ("keyboard-kit-page", [FOCUSED, 0, 0], "Shop"),
        ("keyboard-kit-pane", [0, 0, 0], ""),
    ] {
        let found = focused(&view(test, says)).expect(test).expect(test);
        assert_eq!(found.name, name, "{test}");
        assert_eq!(found.state.password, name == "Password", "{test}");
    }
}

#[test]
fn in_a_frame_inside_a_webkitgtk_page_it_is_the_innermost_too() {
    let things = vec![
        thing("/frame", (23, ""), 0, &["/pane"]),
        thing("/pane", (49, ""), 0, &["/page"]),
        thing("/page", (PAGE, "Shop"), 0, &["/inner"]),
        thing("/inner", (49, ""), FOCUSED, &["/form"]),
        thing("/form", (PAGE, "Card"), FOCUSED, &["/secret"]),
        thing("/secret", (PASSWORD, "Password"), FOCUSED, &[]),
    ];
    let found = focused(&app("keyboard-kit-frame", things)).expect("a look");
    assert_eq!(found.expect("the field").name, "Password");
}

#[test]
fn what_holds_no_page_keeps_the_keyboard_it_says_it_has() {
    for role in [49, 31] {
        let things = vec![
            thing("/frame", (23, ""), 0, &["/holder"]),
            thing("/holder", (role, "Holder"), FOCUSED, &["/row"]),
            thing("/row", (32, "Row"), FOCUSED, &[]),
        ];
        let found = focused(&app("keyboard-holder", things)).expect("a look");
        assert_eq!(found.expect("the holder").name, "Holder", "{role}");
    }
}
