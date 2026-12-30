//! `plan`, which call an action becomes, and `perform`, against an app
//! that answers as in `tree_tests` and logs the calls that act. Which call
//! each action comes to on each widget kind of GTK 3 is the table of
//! `act`; the names of actions here are the ones `GetName` gave on GTK
//! 3.24 widgets (at-spi2-core 2.60) in a stand-in app.

use std::sync::{Arc, Mutex};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::ElementAction;
use zbus::Variant;
use zbus::message::Message;
use zbus::wire::ObjectPath;

use crate::act::perform;
use crate::act_select_tests::Group;
use crate::bus::{Bus, DAEMON};
use crate::bus_tests::{Fake, LIMIT, back, ended, member, refuse};
use crate::gone::APP_GONE;
use crate::tree::Kept;
use crate::tree_tests::{ENTRY, SHOWN, Thing, node, says};

const EXPANDABLE: u64 = 1 << 9;
const EXPANDED: u64 = 1 << 10;
const SELECTABLE: u64 = 1 << 22;
const SELECTED: u64 = 1 << 23;
const ACTIVE: u64 = 1 << 1;
/// Enabled, sensitive, showing and visible, and not focusable.
const PLAIN: u64 = 1_124_075_776 & !(1 << 11);
/// Focusable, showing and visible, and neither sensitive nor enabled.
const GREYED: u64 = 1_107_298_304;
const COMPONENT: &[&str] = &["Component"];
const PRESSES: &[&str] = &["Action", "Component"];
const EDITS: &[&str] = &["Action", "Component", "EditableText", "Text"];

fn thing(path: &'static str, role: u32, states: u64, actions: &'static [&'static str]) -> Thing {
    Thing {
        path,
        role,
        states,
        offers: PRESSES,
        actions,
        extents: (15, 396, 108, 21),
        ..Thing::default()
    }
}

/// The elements the tests act on, in an app of their own.
pub(crate) fn things() -> Vec<Thing> {
    vec![
        Thing {
            offers: COMPONENT,
            ..thing("/frame", 23, SHOWN | ACTIVE, &[])
        },
        thing("/button", 43, SHOWN, &["click"]),
        thing("/greyed", 43, GREYED, &["click"]),
        thing("/box", 7, SHOWN, &["click"]),
        thing("/switch", 130, SHOWN, &["toggle"]),
        thing("/expander", 62, SHOWN | EXPANDABLE, &["activate"]),
        thing("/opened", 62, SHOWN | EXPANDABLE | EXPANDED, &["activate"]),
        thing(
            "/folder",
            56,
            SHOWN | EXPANDABLE,
            &["expand or contract", "edit", "activate"],
        ),
        Thing {
            offers: COMPONENT,
            ..thing("/row", 32, SHOWN | SELECTABLE, &[])
        },
        Thing {
            offers: COMPONENT,
            ..thing("/picked", 32, SHOWN | SELECTABLE | SELECTED, &[])
        },
        Thing {
            offers: EDITS,
            text: "entry",
            ..thing("/entry", 61, ENTRY, &["activate"])
        },
        Thing {
            offers: EDITS,
            text: "hunter2",
            ..thing("/secret", 40, ENTRY, &["activate"])
        },
        Thing {
            offers: EDITS,
            text: "fixed",
            ..thing("/fixed", 61, ENTRY & !(1 << 7), &["activate"])
        },
        Thing {
            offers: &["Component", "Value"],
            value: 50.0,
            ..thing("/slider", 51, SHOWN, &[])
        },
        Thing {
            offers: COMPONENT,
            ..thing("/label", 29, PLAIN, &[])
        },
        thing("/radio", 44, SHOWN, &["click"]),
        Thing {
            children: &["/menu"],
            ..thing("/combo", 11, SHOWN, &["press"])
        },
        thing("/menu", 33, SHOWN, &[]),
        thing("/file", 33, SHOWN | SELECTABLE, &["click"]),
        Thing {
            children: &["/mitem"],
            ..thing("/menubtn", 62, SHOWN, &["click"])
        },
        thing("/mitem", 35, SHOWN, &["click"]),
    ]
}

/// What the app was asked to do, as `member path argument`.
type Done = Arc<Mutex<Vec<String>>>;

pub(crate) fn acting(test: &str, things: Vec<Thing>, does: Option<bool>) -> (Fake, Done) {
    acting_in(test, things, does, Group::of(&[], false))
}

/// An app of `things` that does what it is asked as `does` says: `Some`
/// is its answer to a call that acts, and `None` is no answer.
pub(crate) fn acting_in(
    test: &str,
    things: Vec<Thing>,
    does: Option<bool>,
    group: Arc<Group>,
) -> (Fake, Done) {
    let done = Done::default();
    let log = done.clone();
    let fake = Fake::start(test, move |call| {
        let asked = member(call);
        let header = call.header();
        let path = header.path()?.as_str().to_owned();
        let body = call.body();
        let record = |argument: String| {
            log.lock()
                .expect("the log")
                .push(format!("{asked} {path} {argument}"));
        };
        match asked.as_str() {
            "DoAction" => record(body.deserialize::<i32>().ok()?.to_string()),
            "SelectChild" => {
                let child = body.deserialize::<i32>().ok()?;
                record(child.to_string());
                let mut selected = group.selected.lock().expect("the group");
                if group.selects {
                    selected.retain(|_| group.multiple);
                    selected.push(child);
                }
                return back(call, &group.selects);
            }
            "ClearSelection" => {
                record(String::new());
                if group.clears {
                    group.selected.lock().expect("the group").clear();
                }
                return back(call, &group.clears);
            }
            "Get" if path == "/list" => {
                let count = group.selected.lock().expect("the group").len();
                return back(call, &Variant::from(count as i32));
            }
            "SetTextContents" => record(body.deserialize::<String>().ok()?),
            "GrabFocus" => record(String::new()),
            "Set" => {
                let (_, _, value) = body.deserialize::<(String, String, Variant)>().ok()?;
                record(format!("{value:?}"));
                return back(call, &());
            }
            "GetIndexInParent" => return back(call, &3_i32),
            "GetState" if path == "/row" || path == "/picked" => {
                let has = group.selected.lock().expect("the group").contains(&3);
                let states = SHOWN | SELECTABLE | if has { SELECTED } else { 0 };
                return back(call, &vec![states as u32, (states >> 32) as u32]);
            }
            "Get" if (path == "/row" || path == "/picked") && asks_parent(call) => {
                let parent = ObjectPath::try_from("/list").ok()?;
                return back(call, &Variant::from((crate::tree_tests::APP, parent)));
            }
            _ => return says(&things, call),
        }
        does.and_then(|did| back(call, &did))
    });
    (fake, done)
}

/// Whether a `Get` asks for the element's parent.
pub(crate) fn asks_parent(call: &Message) -> bool {
    let asked = call.body().deserialize::<(String, String)>();
    asked.is_ok_and(|(_, property)| property == "Parent")
}

fn element(fake: &Fake, path: &str, action: &ElementAction, active: bool) -> Result<(), Error> {
    let mut bus = Bus::open(&fake.door(), LIMIT)?;
    let kept = Kept {
        node: node(path),
        password: path == "/secret",
        parent_selects: path == "/row" || path == "/picked",
        pane: None,
        reads_text: false,
        placeless: false,
    };
    perform(&mut bus, &kept, action, active)
}

pub(crate) fn run(fake: &Fake, path: &str, action: &ElementAction) -> Result<(), Error> {
    element(fake, path, action, true)
}

pub(crate) fn did(done: &Done) -> Vec<String> {
    done.lock().expect("the log").clone()
}

#[test]
fn each_action_becomes_the_call_of_the_interface_that_fits_it() {
    let (fake, done) = acting("calls", things(), Some(true));
    let set = |text: &str| ElementAction::SetValue(text.to_owned());
    for (path, action) in [
        ("/button", ElementAction::Press),
        ("/box", ElementAction::Toggle),
        ("/switch", ElementAction::Toggle),
        ("/switch", ElementAction::Press),
        ("/expander", ElementAction::Expand),
        ("/opened", ElementAction::Collapse),
        ("/folder", ElementAction::Expand),
        ("/entry", ElementAction::Focus),
        ("/entry", set("new text")),
        ("/slider", set(" 42.5 ")),
        ("/row", ElementAction::Press),
        // It is the selected one by then, and costs no call.
        ("/row", ElementAction::Select),
    ] {
        run(&fake, path, &action).unwrap_or_else(|error| panic!("{path} {action:?}: {error}"));
    }
    assert_eq!(
        did(&done),
        [
            "DoAction /button 0",
            "DoAction /box 0",
            "DoAction /switch 0",
            "DoAction /switch 0",
            "DoAction /expander 0",
            "DoAction /opened 0",
            "DoAction /folder 0",
            "GrabFocus /entry ",
            "SetTextContents /entry new text",
            "Set /slider F64(42.5)",
            "ClearSelection /list ",
            "SelectChild /list 3",
        ]
    );
}

#[test]
fn an_element_that_already_is_as_asked_is_left_alone() {
    let (fake, done) = acting_in("already", things(), Some(true), Group::of(&[3], true));
    run(&fake, "/expander", &ElementAction::Collapse).expect("a closed one stays closed");
    run(&fake, "/opened", &ElementAction::Expand).expect("an open one stays open");
    run(&fake, "/picked", &ElementAction::Select).expect("a selected one stays selected");
    assert_eq!(did(&done), Vec::<String>::new());
}

#[test]
fn what_an_element_lacks_or_is_greyed_is_refused_before_any_call() {
    let (fake, done) = acting("refused-first", things(), Some(true));
    let set = ElementAction::SetValue("x".to_owned());
    for (path, action) in [
        ("/greyed", ElementAction::Press),
        ("/greyed", set.clone()),
        ("/label", ElementAction::Toggle),
        ("/fixed", set),
    ] {
        let failed = run(&fake, path, &action).expect_err("refused");
        assert_eq!(failed.code, ErrorCode::Unsupported, "{path} {action:?}");
    }
    assert_eq!(did(&done), Vec::<String>::new());
}

#[test]
fn focus_is_taken_in_the_active_window_only_since_it_would_make_the_window_active() {
    let (fake, done) = acting("active", things(), Some(true));
    let failed = element(&fake, "/entry", &ElementAction::Focus, false).expect_err("not active");
    assert_eq!(failed.code, ErrorCode::Unsupported);
    assert!(
        failed.message.contains("not the active one"),
        "{}",
        failed.message
    );
    assert!(did(&done).is_empty());
}

#[test]
fn a_value_is_written_and_no_value_is_read() {
    let (fake, done) = acting("unread", things(), Some(true));
    let set = ElementAction::SetValue("new".to_owned());
    run(&fake, "/secret", &set).expect("the password field is written");
    run(&fake, "/entry", &set).expect("the entry is written");
    assert_eq!(
        did(&done),
        ["SetTextContents /secret new", "SetTextContents /entry new"]
    );
    let calls = fake.calls();
    for read in ["GetText", "CurrentValue"] {
        assert!(calls.iter().all(|call| !call.ends_with(read)), "{calls:#?}");
    }
}

#[test]
fn an_app_that_says_it_did_not_do_it_or_refuses_the_call_is_not_taken_for_done() {
    let (fake, _) = acting("declined", things(), Some(false));
    let failed = run(&fake, "/button", &ElementAction::Press).expect_err("declined");
    assert_eq!(failed.code, ErrorCode::Unsupported);

    for (name, code) in [
        (
            "org.freedesktop.DBus.Error.UnknownMethod",
            ErrorCode::Unsupported,
        ),
        (
            "org.freedesktop.DBus.Error.UnknownObject",
            ErrorCode::StaleRef,
        ),
        ("org.freedesktop.DBus.Error.Failed", ErrorCode::Io),
    ] {
        let all = Arc::new(things());
        let fake = Fake::start("refused", move |call| match member(call).as_str() {
            "DoAction" => refuse(call, name),
            _ => says(&all, call),
        });
        let failed = run(&fake, "/button", &ElementAction::Press).expect_err(name);
        assert_eq!(failed.code, code, "{name}");
    }
}

#[test]
fn an_element_or_an_app_that_is_gone_is_a_stale_reference() {
    let (fake, done) = acting("gone", things(), Some(true));
    let failed = run(&fake, "/closed", &ElementAction::Press).expect_err("no such object");
    assert_eq!(failed.code, ErrorCode::StaleRef);

    // Destroyed, and still answered for, with no state at all.
    let mut destroyed = things();
    destroyed[1].states = 0;
    let (fake, done_too) = acting("destroyed", destroyed, Some(true));
    let failed = run(&fake, "/button", &ElementAction::Press).expect_err("destroyed");
    assert_eq!(failed.code, ErrorCode::StaleRef);

    for name in APP_GONE {
        let all = Arc::new(things());
        let fake = Fake::start("left", move |call| {
            let header = call.header();
            if header.path()?.as_str() != "/button" {
                return says(&all, call);
            }
            Message::error(&header, name)
                .sender(DAEMON)
                .build(&"no such connection")
                .ok()
        });
        let failed = run(&fake, "/button", &ElementAction::Press).expect_err("the app left");
        assert_eq!(failed.code, ErrorCode::StaleRef, "{name}");
    }
    assert!(did(&done).is_empty() && did(&done_too).is_empty());
}

#[test]
fn an_app_that_never_answers_the_action_ends_it_with_io_at_the_limit() {
    let (fake, done) = acting("silent", things(), None);
    let (failed, took) = ended(move || run(&fake, "/button", &ElementAction::Press));
    let failed = failed.expect_err("the app never answers");
    assert_eq!(failed.code, ErrorCode::Io);
    assert!(
        failed.message.contains("may or may not have happened"),
        "{}",
        failed.message
    );
    assert!(took >= LIMIT && took < LIMIT * 10, "{took:?}");
    // It was asked: the app may have done it.
    assert_eq!(did(&done), ["DoAction /button 0"]);

    // One that is silent before any call of the action is no such case:
    // nothing was asked of it, and the message does not say it was.
    let mut mute = things();
    mute[1].hangs = true;
    let (fake, done) = acting("mute", mute, Some(true));
    let (failed, _) = ended(move || run(&fake, "/button", &ElementAction::Press));
    let failed = failed.expect_err("the app never answers");
    assert_eq!(failed.code, ErrorCode::Io);
    assert!(
        !failed.message.contains("may or may not"),
        "{}",
        failed.message
    );
    assert!(did(&done).is_empty());
}
