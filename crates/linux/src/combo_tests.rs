//! Drop-down lists, against an app that says what GTK 3.24 said of its
//! combo boxes (at-spi2-core 2.60): the menu below a closed one, its items
//! and the lines between them, and the item its Selection names. An item's
//! `click` makes it the one the list has.

use std::sync::{Arc, Mutex};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::ElementAction;
use zbus::wire::ObjectPath;

use crate::act::perform;
use crate::bus::Bus;
use crate::bus_tests::{Fake, LIMIT, back, member};
use crate::tree::{Kept, read_tree};
use crate::tree_tests::{APP, SHOWN, Thing, flat, node, says};

const LIST: &[&str] = &["Action", "Component", "Selection"];
const NONE: &str = "/org/a11y/atspi/null";

fn thing(
    path: &'static str,
    role: u32,
    name: &'static str,
    children: &'static [&'static str],
) -> Thing {
    Thing {
        path,
        role,
        name,
        children,
        states: SHOWN,
        offers: LIST,
        actions: &["click"],
        extents: (15, 396, 108, 21),
        ..Thing::default()
    }
}

/// A window with a list of three options, one of them greyed and two of
/// one name, and a line between; and a list whose popup is a table.
fn things() -> Vec<Thing> {
    vec![
        thing("/frame", 23, "Shop", &["/kind", "/table_list"]),
        thing("/kind", 11, "Kind", &["/menu"]),
        thing(
            "/menu",
            33,
            "",
            &["/person", "/line", "/company", "/state", "/twin", "/twin2"],
        ),
        thing("/person", 35, "Person", &[]),
        thing("/line", 50, "", &[]),
        thing("/company", 35, "Company", &[]),
        Thing {
            states: SHOWN & !(1 << 24 | 1 << 8),
            ..thing("/state", 35, "Government", &[])
        },
        thing("/twin", 35, "Other", &[]),
        thing("/twin2", 35, "Other", &[]),
        thing("/table_list", 11, "As list", &["/table"]),
        thing("/table", 55, "", &["/head", "/cell"]),
        thing("/head", 57, "", &[]),
        thing("/cell", 56, "Uno", &[]),
    ]
}

/// The app, whose list has the option at `/person`, and whose items are
/// chosen by a click when it `takes` one. The table's Selection names its
/// head, as GTK's does.
fn app(test: &str, takes: bool) -> (Fake, Arc<Mutex<Vec<String>>>) {
    let clicked = Arc::new(Mutex::new(Vec::new()));
    let (log, things) = (clicked.clone(), things());
    let has = Mutex::new("/person".to_owned());
    let fake = Fake::start(test, move |call| {
        let header = call.header();
        let path = header.path()?.as_str().to_owned();
        match (member(call).as_str(), path.as_str()) {
            ("GetSelectedChild", "/kind") => back(
                call,
                &(APP, ObjectPath::try_from(has.lock().ok()?.as_str()).ok()?),
            ),
            ("GetSelectedChild", "/table_list") => {
                back(call, &(APP, ObjectPath::try_from("/head").ok()?))
            }
            ("GetSelectedChild", _) => back(call, &(APP, ObjectPath::try_from(NONE).ok()?)),
            ("DoAction", _) => {
                log.lock().expect("the log").push(path.clone());
                if takes {
                    *has.lock().ok()? = path;
                }
                back(call, &true)
            }
            _ => says(&things, call),
        }
    });
    (fake, clicked)
}

fn set(fake: &Fake, path: &str, name: &str) -> Result<(), Error> {
    let mut bus = Bus::open(&fake.door(), LIMIT)?;
    let kept = Kept {
        node: node(path),
        password: false,
        parent_selects: false,
        pane: None,
        reads_text: false,
        placeless: false,
    };
    let action = ElementAction::SetValue(name.to_owned());
    perform(&mut bus, &kept, &action, true)
}

#[test]
fn a_list_reads_as_the_option_it_has_and_can_be_set() {
    let (fake, _) = app("combo-read", true);
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus");
    let (tree, _) = read_tree(&mut bus, node("/frame"), 100, &mut 1).expect("the tree");
    let named = |name: &str| {
        let all = flat(&tree);
        let one = all.into_iter().find(|one| one.name == name);
        let one = one.expect(name);
        let can = one.capabilities;
        (one.value.clone(), can.set_value, can.chosen)
    };
    assert_eq!(named("Kind"), (Some("Person".to_owned()), true, true));
    // Its Selection names the head of the table, which is no option.
    assert_eq!(named("As list"), (None, false, false));
}

#[test]
fn setting_a_list_clicks_the_option_of_that_name() {
    let (fake, clicked) = app("combo-set", true);
    set(&fake, "/kind", "Company").expect("the option is chosen");
    assert_eq!(*clicked.lock().unwrap(), ["/company"]);
}

#[test]
fn a_list_that_falls_silent_after_the_click_is_told_as_one_that_may_have_the_option() {
    let (clicked, things) = (Mutex::new(false), things());
    let fake = Fake::start("combo-silent", move |call| {
        let mut clicked = clicked.lock().ok()?;
        match member(call).as_str() {
            _ if *clicked => None,
            "DoAction" => {
                *clicked = true;
                back(call, &true)
            }
            "GetSelectedChild" => back(call, &(APP, ObjectPath::try_from("/person").ok()?)),
            _ => says(&things, call),
        }
    });
    let failed = set(&fake, "/kind", "Company").expect_err("nothing says that it is chosen");
    assert_eq!(failed.code, ErrorCode::Io);
    let told = "the option was sent a click, and may be chosen: observe the window again: ";
    assert!(failed.message.starts_with(told), "{}", failed.message);
}

#[test]
fn a_name_that_is_no_one_option_that_can_be_chosen_clicks_nothing() {
    let (fake, clicked) = app("combo-none", true);
    for (path, name, why) in [
        ("/kind", "company", "no option of exactly this name"),
        ("/kind", "", "no option of exactly this name"),
        ("/kind", "Other", "several options"),
        ("/kind", "Government", "disabled"),
        ("/table_list", "Uno", "no value that can be set"),
    ] {
        let failed = set(&fake, path, name).expect_err(name);
        assert_eq!(failed.code, ErrorCode::Unsupported, "{name}");
        assert!(failed.message.contains(why), "{name}: {failed}");
    }
    assert_eq!(*clicked.lock().unwrap(), Vec::<String>::new());
}

#[test]
fn a_list_that_does_not_take_the_option_is_not_taken_for_done() {
    let (fake, clicked) = app("combo-kept", false);
    let failed = set(&fake, "/kind", "Company").expect_err("it has the old one");
    assert!(failed.message.contains("does not have it now"), "{failed}");
    assert_eq!(*clicked.lock().unwrap(), ["/company"]);
}
