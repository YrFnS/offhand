//! A point in `act` is a pixel of the picture the latest `observe`
//! returned, and of no other.

use offhand_core::config::Config;
use offhand_core::modes::Mode;
use offhand_core::perception::Bounds;
use offhand_core::platform::fake::{FakePlatform, Received};
use offhand_core::platform::{CaptureTarget, Captured, InputEvent, WindowHandle};
use serde_json::{Value, json};

use super::test_client::{acted, exchange, hello, holds, request};
use super::tools;
use crate::test_desktop::desktop;

const NOTES: CaptureTarget = CaptureTarget::Window(WindowHandle(101));
const MAIL: CaptureTarget = CaptureTarget::Window(WindowHandle(103));
const NO_PICTURE: &str = "stale_ref: a point is a pixel of a picture of the window, and the \
    session sent none with its current snapshot; call observe with `screenshot: true` and name a \
    pixel of that picture";

/// A capture of the rectangle a scripted window has, 800 by 600 screen
/// points from `x`,0, on a display that packs two pixels into a point.
/// The default size cap makes its picture 1568 by 1176 pixels.
fn captured(x: i32) -> Captured {
    let bounds = Bounds {
        x,
        y: 0,
        width: 800,
        height: 600,
    };
    Captured {
        bounds,
        width: 1600,
        height: 1200,
        rgb: vec![200; 1600 * 1200 * 3],
    }
}

/// The desktop with a picture to give of the mail window, which has the
/// keyboard and starts 1280 points left of the main monitor.
fn pictured() -> FakePlatform {
    let mut platform = desktop();
    platform.set_picture(MAIL, captured(-1280));
    platform
}

fn observe(arguments: Value) -> (&'static str, Value) {
    ("observe", arguments)
}

fn act(snapshot: u64, commands: &str) -> (&'static str, Value) {
    ("act", json!({ "snapshot": snapshot, "commands": commands }))
}

/// Calls each tool on a new server whose `observe` adds a picture only
/// when asked. Returns the first text of each result and whether it
/// reports a failure.
fn calls(platform: &mut FakePlatform, mode: Mode, calls: &[(&str, Value)]) -> Vec<(String, bool)> {
    let mut config = Config::default();
    config.screenshot.few_elements = 0;
    let mut input = format!("{}\n", hello());
    for (id, (name, arguments)) in calls.iter().enumerate() {
        let params = json!({ "name": name, "arguments": arguments });
        input.push_str(&format!("{}\n", request(id + 1, "tools/call", params)));
    }
    let replies = exchange(Ok(platform), mode, &config, input.as_bytes());
    let result = |reply: &Value| {
        let text = reply["result"]["content"][0]["text"].as_str().unwrap();
        let failed = reply["result"]["isError"].as_bool().unwrap();
        (text.to_owned(), failed)
    };
    replies[1..].iter().map(result).collect()
}

fn stopped(reason: &str) -> (String, bool) {
    let text = format!("ran 0 lines\nline 1 stopped the batch: {reason}\ndropped 0 lines");
    (text, true)
}

#[test]
fn a_point_is_a_pixel_of_the_picture_observe_returned() {
    let mut platform = pictured();
    let asked = json!({ "app": "mail", "screenshot": true });
    let out = calls(
        &mut platform,
        Mode::Drive,
        &[observe(asked), act(1, "move 784,588\nmove 0,0")],
    );
    assert_eq!(out[1], acted("ran 2 lines"), "{out:?}");
    // The picture was made smaller, of a display with two pixels to a
    // point, of a window left of the main monitor: the pixel in its
    // middle is the screen point in the window's middle.
    let to = |x, y| Received::Input(InputEvent::PointerMove { x, y });
    assert_eq!(platform.received(), [to(-880, 300), to(-1280, 0)]);
}

#[test]
fn a_pixel_the_picture_lacks_is_refused() {
    let mut platform = pictured();
    let asked = json!({ "app": "mail", "screenshot": true });
    let out = calls(
        &mut platform,
        Mode::Drive,
        &[observe(asked), act(1, "move 1568,10")],
    );
    let lacks = "invalid_command: the picture has no pixel 1568,10: it is 1568 by 1176 pixels, \
                 counted from 0,0 at its top left";
    assert_eq!(out[1], stopped(lacks));
    assert!(platform.received().is_empty());
}

#[test]
fn a_point_needs_the_picture_of_the_current_snapshot() {
    let mut platform = pictured();
    let asked = json!({ "app": "mail", "screenshot": true });
    let point = "wait 5\nmove 10,10";
    let out = calls(
        &mut platform,
        Mode::Drive,
        &[
            // A snapshot nobody asked a picture with.
            observe(json!({ "app": "mail" })),
            act(1, point),
            observe(asked.clone()),
            act(2, point),
            // The next snapshot has none again.
            observe(json!({})),
            act(3, point),
        ],
    );
    assert_eq!(out[1], (NO_PICTURE.to_owned(), true));
    let looked = "ran 2 lines\nno screen change seen in 3 looks";
    assert_eq!(out[3], (format!("{looked}{}", holds(2)), false));
    assert_eq!(out[5], (NO_PICTURE.to_owned(), true));
    assert_eq!(platform.received().len(), 1, "the one move that ran");

    // A picture that could not be taken is none: this window has none to
    // give.
    let mut platform = desktop();
    let out = calls(&mut platform, Mode::Drive, &[observe(asked), act(1, point)]);
    assert_eq!(out[1], (NO_PICTURE.to_owned(), true));
    assert!(platform.received().is_empty());
}

#[test]
fn the_picture_a_sparse_window_gets_unasked_counts_too() {
    // Notepad's window holds nothing, so its snapshot comes with a
    // picture. It does not have the keyboard, so the dry run says what
    // drive mode would be asked to do.
    let mut platform = desktop();
    platform.set_picture(NOTES, captured(0));
    let params = |name: &str, arguments: Value| json!({ "name": name, "arguments": arguments });
    let moved = json!({ "snapshot": 1, "commands": "move 5,5" });
    let input = format!(
        "{}\n{}\n{}\n",
        hello(),
        request(1, "tools/call", params("observe", json!({ "window": 101 }))),
        request(2, "tools/call", params("act", moved)),
    );
    let config = Config::default();
    let replies = exchange(Ok(&mut platform), Mode::DryRun, &config, input.as_bytes());
    assert_eq!(replies[1]["result"]["content"][2]["type"], "image");
    assert_eq!(
        replies[2]["result"]["content"][0]["text"],
        "would run 1 line"
    );
}

#[test]
fn a_press_on_a_point_passes_the_gate_through_the_server() {
    // The scripted elements have no place on screen, so nothing says what
    // is at a point, and a caller cannot say yes.
    let mut platform = pictured();
    let asked = json!({ "app": "mail", "screenshot": true });
    let out = calls(
        &mut platform,
        Mode::DryRun,
        &[observe(asked), act(1, "click 784,588")],
    );
    let unjudged = "would run 0 lines\nline 1 stopped the batch: needs_confirm: nothing says \
                    what is at the point 784,588, so a press there cannot be judged\ndropped 0 \
                    lines";
    assert_eq!(out[1], (unjudged.to_owned(), true));
}

#[test]
fn the_description_of_act_says_what_a_point_is() {
    let list = tools::list();
    let act = &list["tools"][1];
    assert_eq!(act["name"], "act");
    let described = act["description"].as_str().unwrap();
    let pixel = "`x,y`, as in `move 640,400`, names a pixel of the latest picture, counted from \
                 its top left";
    assert!(described.contains(pixel), "{described}");
}
