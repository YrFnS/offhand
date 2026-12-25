//! `offhand screenshot`: write a picture of one window or one display as a
//! PNG file, and print where the picture's pixels are on screen.

use std::fs;
use std::path::Path;

use offhand_core::config::Config;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::{Numbered, Screenshot};
use offhand_core::platform::{CaptureTarget, Platform};
use serde_json::{Value, json};

use crate::args::ScreenshotArgs;
use crate::observe::{Advice, choose};
use crate::window_form;

/// What to do next when no one window could be chosen. With no window and
/// no display to capture, nothing is captured.
const ADVICE: Advice = Advice {
    none: "; `offhand windows` lists the open windows, and --display captures a whole display",
    several: "; choose one with --window",
};

/// Captures what `args` choose, writes the picture to `args.out` in place
/// of any file of that name, and returns the text form and the JSON form
/// of what the picture shows.
pub fn run(
    args: &ScreenshotArgs,
    config: &Config,
    platform: &mut dyn Platform,
) -> Result<(String, Value), Error> {
    let chars = config.limits.snapshot_text_chars;
    let (target, line, key, shown) = match args.display {
        Some(number) => (
            CaptureTarget::Display(number),
            format!("display {number}"),
            "display",
            json!(number),
        ),
        None => {
            let window = choose(&args.pick, platform.windows()?, &ADVICE)?;
            (
                CaptureTarget::Window(window.handle),
                format!("window {}", window_form::text(&window, chars)),
                "window",
                window_form::json(&window, chars),
            )
        }
    };
    let (text, mut data) = save(target, (&args.out, None), config, platform)?;
    data[key] = shown;
    Ok((format!("{line}\n{text}"), data))
}

/// Captures `target`, writes the picture to `out` in place of any file of
/// that name, and returns what `print` says of it. `offhand observe
/// --screenshot` takes its picture here too, with the elements whose numbers
/// are drawn on it when it is asked for those.
pub fn save(
    target: CaptureTarget,
    (out, numbered): (&Path, Option<&[Numbered]>),
    config: &Config,
    platform: &mut dyn Platform,
) -> Result<(String, Value), Error> {
    let shot = Screenshot::new(platform.capture(target)?, config.screenshot.side_pixels)?;
    let (shot, drawn) = shot.with_numbers(numbered.unwrap_or_default());
    fs::write(out, shot.to_png()).map_err(|error| {
        Error::new(
            ErrorCode::Io,
            format!("the picture was not written to {}: {error}", out.display()),
        )
    })?;
    let (mut text, mut data) = print(&shot);
    if numbered.is_some() {
        text += &format!("{}\n", numbers(drawn));
        data["numbers"] = drawn.into();
    }
    Ok((text, data))
}

/// What is said of a picture that `drawn` elements have their number on.
pub fn numbers(drawn: usize) -> String {
    match drawn {
        0 => "no numbers: no element that takes a command has a place on it".to_owned(),
        1 => "the number of 1 element is drawn on it".to_owned(),
        _ => format!("the numbers of {drawn} elements are drawn on it"),
    }
}

/// The picture's size, the place on screen it shows and the scale between
/// the two, as three lines of text and as JSON. The pixel `x,y` of the
/// picture starts at the screen point `screen x + x * scale across`,
/// `screen y + y * scale down`.
pub fn print(shot: &Screenshot) -> (String, Value) {
    let (bounds, (width, height), (across, down)) = (shot.bounds, shot.captured, shot.scale());
    let scaled = if shot.scaled_down() {
        format!(", scaled down from {width}x{height}")
    } else {
        String::new()
    };
    let text = format!(
        "image {}x{} pixels{scaled}\nscreen {},{} {}x{} points\nscale {across} {down} points per pixel\n",
        shot.width, shot.height, bounds.x, bounds.y, bounds.width, bounds.height
    );
    let data = json!({
        "image": { "width": shot.width, "height": shot.height },
        "captured": { "width": width, "height": height },
        "scaled_down": shot.scaled_down(),
        "screen": {
            "x": bounds.x,
            "y": bounds.y,
            "width": bounds.width,
            "height": bounds.height,
        },
        "scale": { "x": across, "y": down },
    });
    (text, data)
}
