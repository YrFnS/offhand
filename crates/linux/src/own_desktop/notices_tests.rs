//! What the apps of the agent's own desktop notify of, read and pressed as a
//! window, with a connection of the test's own in the place of an app.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use offhand_core::config::Apps;
use offhand_core::error::ErrorCode;
use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, ElementHandle, Platform, RawElement};
use zbus::OwnedVariant;

use super::NOTICES;
use super::live_app::{Desk, soon};
use crate::bus::{Bus, read};
use crate::local::Door;
use crate::platform_tests::{PATIENCE, turn};
use crate::tree_tests::flat;

const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";

/// An app that shows notifications and hears what becomes of them.
struct App(Bus);

impl App {
    fn new(desk: &Desk) -> Self {
        let own = desk.platform.own.as_ref().expect("a desktop of its own");
        let door = Door::File(own.room.folder().join("bus"));
        let mut bus = Bus::open(&door, PATIENCE).expect("its session bus");
        let rule = format!("type='signal',interface='{NAME}'");
        let daemon = crate::bus::DAEMON;
        let path = "/org/freedesktop/DBus";
        let asked = bus.method(daemon, path, daemon, "AddMatch", &rule);
        let heard = bus.answers(&[asked.expect("a call")]).expect("an answer");
        assert!(heard[0].is_ok(), "{heard:?}");
        Self(bus)
    }

    fn shows(&mut self, replaces: u32, title: &str, actions: &[&str], stays: bool) -> u32 {
        let mut hints: HashMap<&str, OwnedVariant> = HashMap::new();
        hints.insert("resident", OwnedVariant::from(stays));
        let what = (
            "Mail", replaces, "icon", title, "From Sam", actions, hints, -1,
        );
        let call = self.0.method(NAME, PATH, NAME, "Notify", &what);
        let answer = self.0.answers(&[call.expect("a call")]).expect("an answer");
        read(&answer[0]).unwrap_or_else(|| panic!("an id: {answer:?}"))
    }

    /// The next signal, as its name and its number, and the key it names.
    fn hears(&mut self) -> (String, u32, String) {
        let until = Instant::now() + PATIENCE;
        while Instant::now() < until {
            let came = self.0.comes(Duration::from_millis(50)).expect("the bus");
            let Some(came) = came else { continue };
            let member = came.header().member().map(ToString::to_string);
            let member = member.unwrap_or_default();
            if let Ok((id, key)) = came.body().deserialize::<(u32, String)>() {
                return (member, id, key);
            }
            if let Ok((id, why)) = came.body().deserialize::<(u32, u32)>() {
                return (member, id, why.to_string());
            }
        }
        panic!("no signal came");
    }
}

fn heard(name: &str, id: u32, what: &str) -> (String, u32, String) {
    (name.to_owned(), id, what.to_owned())
}

fn button(tree: &RawElement, name: &str) -> ElementHandle {
    let all = flat(tree);
    let named = |one: &&&RawElement| one.role == Role::Button && one.name == name;
    all.iter().find(named).expect("a button").handle
}

#[test]
#[ignore = "starts virtual X servers of its own"]
fn a_notification_is_listed_pressed_and_dismissed_as_a_window() {
    let _turn = turn();
    let mut desk = Desk::new("own-notices");
    assert_eq!(desk.titles(), Vec::<String>::new(), "none is shown yet");
    let mut app = App::new(&desk);
    let first = app.shows(0, "New mail", &["default", "", "reply", "Reply"], false);
    let second = app.shows(0, "Low battery", &[], false);
    assert_ne!(first, second);
    assert_eq!(desk.titles(), ["Notifications"]);
    let told = [desk.platform.notes().len(), desk.platform.notes().len()];
    assert_eq!(told, [1, 0], "it is said once");
    let tree = desk.platform.snapshot(NOTICES).expect("it is read");
    let names: Vec<&str> = flat(&tree).iter().map(|one| one.name.as_str()).collect();
    let newest = ["Notifications", "Mail: Low battery", "From Sam", "Dismiss"];
    let older = ["Mail: New mail", "From Sam", "default", "Reply", "Dismiss"];
    assert_eq!(names, [&newest[..], &older[..]].concat());
    // A glance leaves the handles of the reading as they are.
    let glanced = desk.platform.glance(NOTICES).expect("a glance");
    assert!(glanced.is_some());
    let reply = button(&tree, "Reply");
    let now = desk.platform.element(reply).expect("the button");
    assert_eq!((now.name.as_str(), now.capabilities.press), ("Reply", true));
    let press = ElementAction::Press;
    desk.platform.act(reply, &press).expect("it is pressed");
    assert_eq!(app.hears(), heard("ActionInvoked", first, "reply"));
    assert_eq!(app.hears(), heard("NotificationClosed", first, "2"));
    // It is gone, and its button with it.
    for gone in [
        desk.platform.act(reply, &press),
        desk.platform.element(reply).map(drop),
    ] {
        assert_eq!(gone.expect_err("gone").code, ErrorCode::StaleRef);
    }
    let dismiss = button(&tree, "Dismiss");
    desk.platform.act(dismiss, &press).expect("it is dismissed");
    assert_eq!(app.hears(), heard("NotificationClosed", second, "2"));
    assert_eq!(desk.titles(), Vec::<String>::new());
}

#[test]
#[ignore = "starts virtual X servers of its own"]
fn an_app_replaces_and_takes_back_what_it_shows_and_one_can_stay() {
    let _turn = turn();
    let mut desk = Desk::new("own-notices-app");
    let mut app = App::new(&desk);
    let id = app.shows(0, "Half done", &["stop", "Stop"], true);
    let tree = desk.platform.snapshot(NOTICES).expect("it is read");
    let stop = button(&tree, "Stop");
    assert_eq!(
        app.shows(id, "Nearly done", &["stop", "Stop now"], true),
        id
    );
    // What a press would do now is read again, for the safety gate.
    let now = desk.platform.element(stop).expect("the button");
    assert_eq!(now.name, "Stop now");
    let press = ElementAction::Press;
    desk.platform.act(stop, &press).expect("it is pressed");
    assert_eq!(app.hears(), heard("ActionInvoked", id, "stop"));
    assert_eq!(desk.titles(), ["Notifications"], "it stays");
    let call = app.0.method(NAME, PATH, NAME, "CloseNotification", &id);
    let answer = app.0.answers(&[call.expect("a call")]).expect("an answer");
    assert!(answer[0].is_ok(), "{answer:?}");
    assert!(soon(|| desk.titles().is_empty()));
    for left in 0..60 {
        app.shows(0, &format!("Number {left}"), &[], false);
    }
    let tree = desk.platform.snapshot(NOTICES).expect("it is read");
    assert_eq!(tree.children.len(), 50, "the oldest are let go");
    assert_eq!(tree.children[0].name, "Mail: Number 59");
}

/// An app that the `[apps]` settings keep out goes by the name it gives itself
/// and by that of its program, here this test's.
#[test]
#[ignore = "starts virtual X servers of its own"]
fn an_app_that_is_kept_out_shows_the_agent_no_notification() {
    let _turn = turn();
    let mut desk = Desk::new("own-notices-kept");
    let mut app = App::new(&desk);
    app.shows(0, "New mail", &["reply", "Reply"], false);
    let tree = desk.platform.snapshot(NOTICES).expect("it is read");
    let reply = button(&tree, "Reply");
    let program = std::env::current_exe().expect("this program");
    let program = program.file_name().expect("its name").to_string_lossy();
    let kept = |hidden: &[&str], only: &str| Apps {
        hidden: hidden.iter().map(|name| (*name).to_owned()).collect(),
        only: only.to_owned(),
    };
    for apps in [
        kept(&["mail"], ""),
        kept(&[&program], ""),
        kept(&[], "maps"),
    ] {
        desk.platform.set_apps(&apps);
        assert_eq!(desk.titles(), Vec::<String>::new(), "{apps:?}");
        assert_eq!(desk.platform.notes(), Vec::<String>::new(), "{apps:?}");
        assert!(desk.platform.snapshot(NOTICES).is_err(), "{apps:?}");
        assert!(desk.platform.element(reply).is_err(), "{apps:?}");
        let pressed = desk.platform.act(reply, &ElementAction::Press);
        assert_eq!(pressed.expect_err("kept out").code, ErrorCode::StaleRef);
    }
    // What is shown of the others says nothing of it.
    desk.platform.set_apps(&kept(&["bank"], ""));
    assert_eq!(desk.titles(), ["Notifications"]);
    assert_eq!(desk.platform.notes().len(), 1);
}
