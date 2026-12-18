//! `offhand displays`: list the displays of the desktop.

use offhand_core::error::Error;
use offhand_core::perception::Bounds;
use offhand_core::platform::{Display, Platform};
use serde_json::{Value, json};

/// The text form, one line per display, and the JSON form. A line is
/// `<number> <x>,<y> <width>x<height> scale <percent>%`, then `primary`
/// for the main display. The number is the one `screenshot --display`
/// takes, and the place and the size are in screen points.
pub fn run(platform: &mut dyn Platform) -> Result<(String, Value), Error> {
    let displays = platform.displays()?;
    let (mut text, mut list) = (String::new(), Vec::new());
    for display in &displays {
        // Taken apart by field, so a new field stops the build here.
        let Display {
            number,
            bounds:
                Bounds {
                    x,
                    y,
                    width,
                    height,
                },
            scale_percent,
            primary,
        } = display;
        let main = if *primary { " primary" } else { "" };
        text.push_str(&format!(
            "{number} {x},{y} {width}x{height} scale {scale_percent}%{main}\n"
        ));
        list.push(json!({
            "number": number,
            "bounds": { "x": x, "y": y, "width": width, "height": height },
            "scale_percent": scale_percent,
            "primary": primary,
        }));
    }
    Ok((text, json!({ "displays": list })))
}
