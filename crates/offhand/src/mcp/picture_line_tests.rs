//! The line about a picture: which of its numbers `act` takes, its form
//! after a snapshot as JSON, and the room it is given.

use offhand_core::config::Config;
use offhand_core::modes::Mode;
use offhand_core::perception::{Bounds, Screenshot};
use offhand_core::platform::{CaptureTarget, Captured, WindowHandle};
use serde_json::{Value, json};

use super::picture::{LINE_BYTES, about};
use super::test_client::{exchange, hello, request};
use crate::test_desktop::desktop;

fn captured(bounds: Bounds) -> Captured {
    Captured {
        bounds,
        width: 8,
        height: 6,
        rgb: vec![9; 8 * 6 * 3],
    }
}

/// The content after the snapshot of an `observe` of the Notepad window as
/// JSON, with `picture` to be had of it.
fn after(picture: Option<Captured>) -> Vec<Value> {
    let mut platform = desktop();
    if let Some(picture) = picture {
        platform.set_picture(CaptureTarget::Window(WindowHandle(101)), picture);
    }
    let arguments = json!({ "window": 101, "json": true });
    let params = json!({ "name": "observe", "arguments": arguments });
    let input = format!("{}\n{}\n", hello(), request(1, "tools/call", params));
    let config = Config::default();
    let replies = exchange(
        Ok(&mut platform),
        Mode::Background,
        &config,
        input.as_bytes(),
    );
    assert_eq!(replies[1]["result"]["isError"], false, "{}", replies[1]);
    let content = replies[1]["result"]["content"].as_array().unwrap();
    // Each text is JSON by itself.
    let texts = content.iter().filter_map(|item| item["text"].as_str());
    let read: Vec<Value> = texts
        .map(|text| serde_json::from_str(text).unwrap())
        .collect();
    read[1..].to_vec()
}

#[test]
fn after_json_the_line_is_json_and_says_what_a_point_is() {
    let bounds = Bounds {
        x: 10,
        y: 20,
        width: 4,
        height: 3,
    };
    let wanted = json!({
        "image": { "width": 8, "height": 6 },
        "captured": { "width": 8, "height": 6 },
        "scaled_down": false,
        "screen": { "x": 10, "y": 20, "width": 4, "height": 3 },
        "scale": { "x": 0.5, "y": 0.5 },
        "point": "a point in act is a pixel of this image, 0,0 to 7,5, not a place on screen",
    });
    assert_eq!(after(Some(captured(bounds))), [wanted]);
    // As `offhand observe --screenshot --json` names it.
    let none = json!({ "no_picture": {
        "code": "unsupported", "message": "the window 101 shows no picture",
    }});
    assert_eq!(after(None), [none]);
}

/// The room is set aside before the picture is taken.
#[test]
fn the_longest_line_fits_the_room_it_is_given() {
    let bounds = Bounds {
        x: i32::MIN,
        y: i32::MIN,
        width: u32::MAX,
        height: u32::MAX - 1,
    };
    let captured = Captured {
        width: 7,
        height: 9,
        rgb: vec![9; 7 * 9 * 3],
        ..captured(bounds)
    };
    let shot = Screenshot::new(captured, 1568).unwrap();
    for json in [false, true] {
        let line = about(&shot, Some(usize::MAX), json);
        // As it stands in the reply, without the quotation marks around it.
        let written = Value::from(line.as_str()).to_string().len() - 2;
        // Six numbers of one digit here can have ten, and a picture that was
        // scaled down says from what, with two numbers more.
        let longest = written + 6 * 9 + ", scaled down from ".len() + 2 * 10 + 1;
        // A scale can be longer than here.
        assert!(longest + 2 * 14 <= LINE_BYTES, "{longest}: {line}");
    }
}
