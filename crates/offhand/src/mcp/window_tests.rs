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

use super::test_client::{BACKGROUND, act, calls, exchange, failed, hello, observe_mail, request};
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
                 latest picture of the window, and a `window` line has run since that picture \
                 was sent";
    assert!(*failed && text.starts_with(stale), "{text}");
    assert_eq!(
        platform.window_changes(),
        [(MAIL, WindowChange::Move { x: 100, y: 80 })]
    );
    // Only the point before the line took the pointer anywhere.
    let to = Received::Input(InputEvent::PointerMove { x: -1270, y: 10 });
    assert_eq!(platform.received(), [to]);
}

#[test]
fn window_front_presses_one_key_and_says_refused_when_the_window_stays_behind() {
    let mut platform = machine();
    platform.set_front_rule(FrontRule::Never);
    let tree = platform.snapshot(MAIL).expect("the fake has the tree");
    let listed = platform.windows().expect("the fake lists");
    let mail = listed.into_iter().find(|window| window.handle == MAIL);
    let mut mail = mail.expect("the mail window is listed");
    mail.focused = false;
    platform.set_window(mail, tree);

    let asked = [observe_mail(), act(1, "window front\nkey enter")];
    let out = calls(&mut platform, Mode::Drive, &asked);
    let (text, failed) = &out[1];
    let refused = "ran 0 lines\nline 1 stopped the batch: refused: `window front` was asked for \
                   and the window does not read so: it is neither minimized nor maximized, at \
                   -1280,0, 800 by 600, and not in front.";
    assert!(*failed && text.starts_with(refused), "{text}");
    assert!(text.ends_with("\ndropped 1 line"), "{text}");
    let ctrl = InputKey::Modifier(Modifier::Ctrl);
    let pressed = [InputEvent::KeyDown(ctrl), InputEvent::KeyUp(ctrl)];
    assert_eq!(platform.received(), pressed.map(Received::Input));
}

#[test]
fn background_mode_answers_needs_drive_on_the_persons_desktop() {
    let mut platform = machine();
    let lines = act(1, "window minimize\nwindow restore");
    let out = calls(&mut platform, BACKGROUND, &[observe_mail(), lines]);
    let stopped = "ran 0 lines\nline 1 stopped the batch: needs_drive: background mode cannot do \
                   this: a `window` line changes what the person sees on their desktop\ndropped 1 \
                   line";
    assert_eq!(out[1], failed(stopped));
    assert!(platform.window_changes().is_empty());
}
