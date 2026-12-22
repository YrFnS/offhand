//! `window` lines through the `act` tool, on the scripted mail window.

use offhand_core::actions::WindowChange;
use offhand_core::config::Config;
use offhand_core::modes::Mode;
use offhand_core::perception::Bounds;
use offhand_core::platform::fake::{FakePlatform, FrontRule, Received};
use offhand_core::platform::{
    CaptureTarget, Captured, Display, InputEvent, InputKey, Modifier, Platform, WindowHandle,
};
use serde_json::{Value, json};

use super::test_client::{
    BACKGROUND, act, calls, calls_on, exchange, failed, hello, observe_mail, request,
};
use crate::test_desktop::desktop;

const MAIL: WindowHandle = WindowHandle(103);

/// The scripted desktop on one display that holds the mail window, with a
/// picture to give of that window: a pixel to each screen point.
fn machine() -> FakePlatform {
    let mut platform = desktop();
    let bounds = Bounds {
        x: -1920,
        y: 0,
        width: 3840,
        height: 1080,
    };
    platform.set_displays(vec![Display {
        number: 1,
        bounds,
        scale_percent: 100,
        primary: true,
    }]);
    let shown = Bounds {
        x: -1280,
        y: 0,
        width: 800,
        height: 600,
    };
    let picture = Captured {
        bounds: shown,
        width: 800,
        height: 600,
        rgb: vec![200; 800 * 600 * 3],
    };
    platform.set_picture(CaptureTarget::Window(MAIL), picture);
    platform
}

#[test]
fn drive_runs_a_window_line_and_a_point_of_the_picture_before_it_is_stale() {
    let mut platform = machine();
    let lines = "move 10,10\nwindow move 100,80\nmove 10,10";
    let call = |id: u8, name: &str, arguments: Value| {
        let params = json!({ "name": name, "arguments": arguments });
        format!("{}\n", request(id, "tools/call", params))
    };
    let input = [
        format!("{}\n", hello()),
        call(1, "observe", json!({ "app": "mail", "screenshot": true })),
        call(2, "act", json!({ "snapshot": 1, "commands": lines })),
    ]
    .concat();
    let config = Config::default();
    let replies = exchange(Ok(&mut platform), Mode::Drive, &config, input.as_bytes());
    let acted = &replies[2]["result"];
    let text = acted["content"][0]["text"].as_str().expect("a text");
    let failed = &(acted["isError"] == true);
    let stale = "ran 2 lines\nline 3 stopped the batch: stale_ref: a point is a pixel of the \
                 latest picture of the window, and a `window` line came since that picture was \
                 sent";
    assert!(*failed && text.starts_with(stale), "{text}");
    assert_eq!(
        platform.window_changes(),
        [(MAIL, WindowChange::Move { x: 100, y: 80 })]
    );
    // Only the point before the line took the pointer anywhere.
    let to = Received::Input(InputEvent::PointerMove { x: -1270, y: 10 });
    assert_eq!(platform.received(), [to]);
}

/// The mail window behind another, on a desktop that never gives the
/// front.
fn mail_behind() -> FakePlatform {
    let mut platform = machine();
    platform.set_front_rule(FrontRule::Never);
    let tree = platform.snapshot(MAIL).expect("the fake has the tree");
    let listed = platform.windows().expect("the fake lists");
    let mail = listed.into_iter().find(|window| window.handle == MAIL);
    let mut mail = mail.expect("the mail window is listed");
    mail.focused = false;
    platform.set_window(mail, tree);
    platform
}

#[test]
fn window_front_says_refused_when_the_window_stays_behind_and_presses_a_key_only_if_set() {
    let refused = "ran 0 lines\nline 1 stopped the batch: refused: `window front` was asked for \
                   and the window does not read so: it is neither minimized nor maximized, at \
                   -1280,0, 800 by 600, and not in front. The system gives the front to a \
                   program in the background only at times, and did not now";
    let asked = [observe_mail(), act(1, "window front\nkey enter")];

    // The default config asks once and presses nothing.
    let mut platform = mail_behind();
    let out = calls(&mut platform, Mode::Drive, &asked);
    let (text, failed) = &out[1];
    assert!(
        *failed && text.starts_with(&format!("{refused}. The person")),
        "{text}"
    );
    let end = "\ndropped 1 line\nsnapshot 1 still holds: the window reads as before";
    assert!(text.ends_with(end), "{text}");
    assert!(platform.received().is_empty());
    assert_eq!(platform.window_changes(), [(MAIL, WindowChange::Front)]);

    // `drive.front_tap` presses Ctrl once and asks again.
    let mut platform = mail_behind();
    let mut config = Config::default();
    config.drive.front_tap = true;
    let out = calls_on(Ok(&mut platform), Mode::Drive, &config, &asked);
    let (text, failed) = &out[1];
    let tapped = format!("{refused}, also after a key press of offhand's own.");
    assert!(*failed && text.starts_with(&tapped), "{text}");
    let ctrl = InputKey::Modifier(Modifier::Ctrl);
    let pressed = [InputEvent::KeyDown(ctrl), InputEvent::KeyUp(ctrl)];
    assert_eq!(platform.received(), pressed.map(Received::Input));
    assert_eq!(platform.window_changes().len(), 2);
}

#[test]
fn background_mode_answers_needs_drive_on_the_persons_desktop() {
    let mut platform = machine();
    let lines = act(1, "window minimize\nwindow restore");
    let out = calls(&mut platform, BACKGROUND, &[observe_mail(), lines]);
    let stopped = "ran 0 lines\nline 1 stopped the batch: needs_drive: background mode cannot do \
                   this: a `window` line changes what the person sees on their desktop\ndropped 1 \
                   line\nsnapshot 1 still holds: the window reads as before";
    assert_eq!(out[1], failed(stopped));
    assert!(platform.window_changes().is_empty());
}
