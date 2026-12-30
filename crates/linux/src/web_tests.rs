//! The controls of a web page as Chromium 159 gives them (at-spi2-core
//! 2.62): no field offers EditableText, an action is called by what it
//! does, and the menu below a drop-down list, not the list, has the
//! Selection.

use std::sync::{Arc, Mutex};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::ElementAction;
use zbus::Variant;
use zbus::wire::ObjectPath;

use crate::act::perform;
use crate::act_tests::{asks_parent, run, things};
use crate::bus::Bus;
use crate::bus_tests::{Fake, LIMIT, back, member, refuse};
use crate::mapping::{Facts, Held};
use crate::tree::{Kept, read_tree};
use crate::tree_tests::{APP, ENTRY, SHOWN, Thing, flat, node, says};

const EDITABLE: u64 = 1 << 7;
const EXPANDABLE: u64 = 1 << 9;
const SELECTABLE: u64 = 1 << 22;
const CHECKABLE: u64 = 1 << 41;
const READ_ONLY: u64 = 1 << 43;
/// Focusable, showing and visible, and neither sensitive nor enabled.
const GREYED: u64 = 1_107_298_304;

fn facts(role: u32, states: u64, actions: &[&str]) -> Facts {
    let mut facts = Facts {
        role,
        states,
        ..Facts::default()
    };
    facts.offer(&["Action", "Component", "Text"].map(|last| format!("org.a11y.atspi.{last}")));
    facts.actions = actions.iter().map(|name| (*name).to_owned()).collect();
    facts
}

#[test]
fn a_field_reads_as_its_text_and_a_password_never_does() {
    let field = |states| facts(79, states, &["activate", "showcontextmenu"]);
    let entry = field(ENTRY);
    assert_eq!(entry.held(), Held::Text);
    // Nothing on the bus writes into it: drive mode types.
    let can = entry.capabilities();
    assert!(can.typed && !can.set_value && !can.press);
    assert!(facts(11, SHOWN | EDITABLE, &[]).capabilities().typed);
    assert!(facts(40, ENTRY, &["activate"]).capabilities().typed);
    for closed in [facts(11, SHOWN, &[]), facts(29, SHOWN, &[])] {
        assert!(!closed.capabilities().typed);
    }
    // The bus writes a GTK field, and chooses from a list with options.
    let mut written = field(ENTRY);
    written.editable_text = true;
    let mut listed = facts(11, SHOWN | EDITABLE, &[]);
    listed.options = true;
    for set in [written.capabilities(), listed.capabilities()] {
        assert!(set.set_value && !set.typed);
    }
    // A list that can be typed into is a field, and one that cannot is not.
    assert_eq!(facts(11, SHOWN | EDITABLE, &[]).held(), Held::Text);
    assert_eq!(facts(11, SHOWN, &[]).held(), Held::Nothing);
    // Chromium says neither `enabled` nor `sensitive` of a read-only field.
    let fixed = field(GREYED | READ_ONLY);
    assert!(fixed.state().enabled && fixed.held() == Held::Text);
    assert!(!fixed.capabilities().typed);
    assert!(!field(GREYED | EDITABLE).state().enabled);

    assert_eq!(facts(40, ENTRY, &["activate"]).held(), Held::Nothing);
    let inside = Facts {
        inside_password: true,
        ..entry
    };
    assert_eq!(inside.held(), Held::Nothing);
}

#[test]
fn an_action_is_known_by_the_name_chromium_gives_it() {
    let menu = "showcontextmenu";
    for (role, states, name) in [
        (88, SHOWN, "jump"),
        (35, SHOWN | SELECTABLE, "select"),
        (44, SHOWN | CHECKABLE, "check"),
        (44, SHOWN | CHECKABLE, "uncheck"),
    ] {
        let one = facts(role, states, &[name, menu]);
        assert_eq!(one.press_action(), Some(0), "{role} {name}");
        assert_eq!(one.toggle_action(), None, "{role} {name}");
    }
    for (role, name) in [
        (7, "check"),
        (7, "uncheck"),
        (7, "dodefault"),
        (62, "check"),
    ] {
        let one = facts(role, SHOWN | CHECKABLE, &[name, menu]);
        assert_eq!(one.toggle_action(), Some(0), "{role} {name}");
    }
    // Every other element has a `doDefault`, which says nothing of itself.
    let words = facts(73, SHOWN, &["dodefault", menu]).capabilities();
    assert!(!words.press && !words.toggle);
}

fn thing(
    path: &'static str,
    (role, name): (u32, &'static str),
    offers: &'static [&'static str],
    children: &'static [&'static str],
) -> Thing {
    Thing {
        path,
        role,
        name,
        states: SHOWN,
        offers,
        actions: &["select"],
        children,
        extents: (181, 272, 77, 20),
        ..Thing::default()
    }
}

/// A page with a drop-down list, two of its options in a group.
fn page() -> Vec<Thing> {
    const PLAIN: &[&str] = &["Action", "Component", "Text"];
    let list = thing("/city", (11, "City"), PLAIN, &["/menu"]);
    vec![
        thing("/frame", (23, "Shop"), &["Component"], &["/city"]),
        Thing {
            states: SHOWN | EXPANDABLE,
            ..list
        },
        thing(
            "/menu",
            (33, ""),
            &["Action", "Selection"],
            &["/basra", "/north"],
        ),
        thing("/basra", (35, "Basra"), PLAIN, &[]),
        thing(
            "/north",
            (39, "North"),
            PLAIN,
            &["/erbil", "/duhok", "/mosul"],
        ),
        thing("/erbil", (35, "Erbil"), PLAIN, &[]),
        thing("/duhok", (35, "Duhok"), PLAIN, &[]),
        // Chromium says no state at all of a disabled option.
        Thing {
            states: 0,
            ..thing("/mosul", (35, "Mosul"), PLAIN, &[])
        },
    ]
}

/// The page, which has the option it was told to take at the `late`th
/// question for it after that.
fn shop(test: &str, late: u32) -> Fake {
    let (things, has) = (page(), Mutex::new(("/basra".to_owned(), None::<String>, 0)));
    Fake::start(test, move |call| {
        let path = call.header().path()?.as_str().to_owned();
        let mut has = has.lock().ok()?;
        match (member(call).as_str(), path.as_str()) {
            ("GetSelectedChild", "/menu") => {
                if has.1.is_some() {
                    has.2 += 1;
                }
                if has.2 >= late
                    && let Some(next) = has.1.take()
                {
                    has.0 = next;
                }
                back(call, &(APP, ObjectPath::try_from(has.0.as_str()).ok()?))
            }
            ("DoAction", _) => {
                has.1 = Some(path);
                back(call, &true)
            }
            _ => says(&things, call),
        }
    })
}

#[test]
fn a_drop_down_list_reads_as_its_option_and_takes_one_that_is_in_a_group() {
    let fake = shop("web-list", 3);
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus");
    let mut city = || {
        let (tree, _) = read_tree(&mut bus, node("/frame"), 100, &mut 1).expect("the tree");
        let all = flat(&tree);
        let one = all.into_iter().find(|one| one.name == "City");
        let one = one.expect("the list");
        (one.value.clone(), one.capabilities.set_value)
    };
    assert_eq!(city(), (Some("Basra".to_owned()), true));
    let kept = Kept {
        node: node("/city"),
        password: false,
        parent_selects: false,
        pane: None,
        reads_text: false,
        placeless: false,
    };
    let set = |name: &str| {
        let mut bus = Bus::open(&fake.door(), LIMIT)?;
        perform(&mut bus, &kept, &ElementAction::SetValue(name.into()), true)
    };
    // The page has it a moment after the app answered.
    set("Duhok").expect("the option is chosen");
    assert_eq!(city().0.as_deref(), Some("Duhok"));
    for (name, why) in [("North", "no option"), ("Mosul", "disabled")] {
        let failed = set(name).expect_err(name);
        assert_eq!(failed.code, ErrorCode::Unsupported, "{name}");
        assert!(failed.message.contains(why), "{name}: {failed}");
    }
}

/// The things of `act_tests` whose `/row` is a tab of a page.
fn tabs() -> Vec<Thing> {
    let mut things = things();
    let row = things.iter_mut().find(|one| one.path == "/row");
    let row = row.expect("the row");
    row.offers = &["Action", "Component"];
    row.actions = &["click"];
    things
}

/// What `select` on a tab came to, and the calls that act: the tab is in a
/// group that has another one selected and does not select it, as
/// Chromium's do not. After the click the page has it at the `late`th
/// question, never, or no longer has the tab.
fn chosen(test: &str, late: Option<u32>, closes: bool) -> (Result<(), Error>, Vec<String>) {
    let (things, calls) = (tabs(), Arc::new(Mutex::new(Vec::new())));
    let (log, asked) = (calls.clone(), Mutex::new((false, 0)));
    let fake = Fake::start(test, move |call| {
        let path = call.header().path()?.as_str().to_owned();
        let (mut asked, name) = (asked.lock().ok()?, member(call));
        match (name.as_str(), path.as_str()) {
            ("Get", "/row") if asks_parent(call) => {
                let parent = ObjectPath::try_from("/list").ok()?;
                back(call, &Variant::from((APP, parent)))
            }
            ("GetIndexInParent", _) => back(call, &3_i32),
            ("Get", "/list") => back(call, &Variant::from(1_i32)),
            ("ClearSelection" | "SelectChild" | "DoAction", _) => {
                log.lock().ok()?.push(name.clone());
                asked.0 |= name == "DoAction";
                back(call, &(name != "SelectChild"))
            }
            ("GetState", "/row") if asked.0 => {
                asked.1 += 1;
                let has = late.is_some_and(|late| asked.1 >= late);
                let states = SHOWN | SELECTABLE | if has { 1 << 23 } else { 0 };
                let gone = "org.freedesktop.DBus.Error.UnknownObject";
                if closes {
                    return refuse(call, gone);
                }
                back(call, &vec![states as u32, (states >> 32) as u32])
            }
            _ => says(&things, call),
        }
    });
    let said = run(&fake, "/row", &ElementAction::Select);
    let calls = calls.lock().expect("the log").clone();
    (said, calls)
}

#[test]
fn a_tab_its_group_does_not_select_is_clicked_and_waited_for() {
    let (said, calls) = chosen("web-tab", Some(3), false);
    said.expect("the tab is selected");
    assert_eq!(calls, ["ClearSelection", "SelectChild", "DoAction"]);
}

#[test]
fn a_page_that_takes_no_notice_of_the_click_is_not_told_as_done() {
    let (said, _) = chosen("web-deaf", None, false);
    let failed = said.expect_err("another tab is selected still");
    assert!(failed.message.contains("does not read as"), "{failed}");
}

#[test]
fn an_option_whose_list_closed_on_the_choice_is_done() {
    let (said, _) = chosen("web-closed", None, true);
    said.expect("the list took it and went");
}
