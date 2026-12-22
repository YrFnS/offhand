//! What `act` says of the screen after lines that acted.

use offhand_core::config::{Config, Limits};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::fake::FakePlatform;
use offhand_core::platform::{Platform, WindowHandle};
use serde_json::Value;

use super::holder::Holder;
use super::test_client::{BACKGROUND, act, acted, calls_on, failed, holds, observe_mail, passed};
use super::tools::call;
use crate::test_desktop::desktop;

const MAIL: WindowHandle = WindowHandle(103);

/// Calls one tool of a server that is already open, so a test can change
/// the screen between two calls.
fn tool(holder: &mut Holder, platform: &mut FakePlatform, asked: (&str, Value)) -> (String, bool) {
    let (name, Value::Object(arguments)) = asked else {
        panic!("a tool's arguments are an object");
    };
    let result = call(name, arguments, holder, Ok(platform)).unwrap();
    let text = result["content"][0]["text"].as_str().unwrap();
    (text.to_owned(), result["isError"].as_bool().unwrap())
}

/// A server in background mode that has observed the mail window.
fn observed() -> (Holder, FakePlatform) {
    let mut platform = desktop();
    let mut holder = Holder::new(BACKGROUND, &Config::default()).unwrap();
    let read = tool(&mut holder, &mut platform, observe_mail());
    assert!(!read.1, "{read:?}");
    (holder, platform)
}

#[test]
fn act_says_at_which_look_the_screen_changed() {
    let (mut holder, mut platform) = observed();
    // The field "To" holds another address than the snapshot listed.
    let mut tree = platform.snapshot(MAIL).unwrap();
    tree.children[2].value = Some("ana@example.com".to_owned());
    let windows = platform.windows().unwrap();
    let mail = windows.into_iter().find(|window| window.handle == MAIL);
    platform.set_window(mail.unwrap(), tree);

    let out = tool(&mut holder, &mut platform, act(1, "click #7"));
    let changed = "ran 1 line\nscreen changed, seen at look 1\nsnapshot 2\nwindow 103 \"mail\" ";
    assert!(!out.1 && out.0.starts_with(changed), "{out:?}");
    assert!(
        out.0.contains("\n #4 field \"To\"=\"ana@example.com\""),
        "{out:?}"
    );
    // A batch that stops after a line that acted says it after that.
    let out = tool(&mut holder, &mut platform, act(2, "click #7\nfocus #8"));
    let stopped = "ran 1 line\nline 2 stopped the batch: unsupported: #8 cannot take focus\n\
                   dropped 0 lines\nno screen change seen in 3 looks";
    assert_eq!(out, failed(&format!("{stopped}{}", holds(2))));
}

#[test]
fn act_says_why_the_screen_was_not_read_and_still_passes() {
    let (mut holder, mut platform) = observed();
    // The line asks the platform four things: the stop key, the element,
    // the stop key, the press. The first read of the first look fails.
    // Its message cannot forge a line of the result.
    let hung = Error::new(ErrorCode::Io, "the app hung\nran 9 lines");
    platform.fail_after(4, hung);
    let out = tool(&mut holder, &mut platform, act(1, "click #7"));
    let unread = "ran 1 line\nscreen not read after 0 looks: io: the app hung\\u{a}ran 9 lines";
    assert_eq!(out, passed(&format!("{unread}{}", holds(1))));
    assert_eq!(platform.received().len(), 1);
}

#[test]
fn the_looks_come_from_the_config_and_only_lines_that_act_look() {
    let said = |looks: u32, lines: &str| {
        let config = Config {
            limits: Limits {
                change_looks: looks,
                ..Limits::default()
            },
            ..Config::default()
        };
        let calls = [observe_mail(), act(1, lines)];
        let mut out = calls_on(Ok(&mut desktop()), BACKGROUND, &config, &calls);
        out.remove(1)
    };
    assert_eq!(said(3, "click #7"), acted("ran 1 line"));
    let once = "ran 1 line\nno screen change seen in 1 look";
    let and_holds = |said: &str| passed(&format!("{said}{}", holds(1)));
    assert_eq!(said(1, "click #7"), and_holds(once));
    // A batch that did not look still answers with the window.
    assert_eq!(said(0, "click #7"), and_holds("ran 1 line"));
    assert_eq!(said(3, "wait 1"), and_holds("ran 1 line"));
}
