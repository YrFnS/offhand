//! `offhand windows`: list the open windows.

use offhand_core::config::Limits;
use offhand_core::error::Error;
use offhand_core::platform::Platform;
use serde_json::{Value, json};

use crate::window_form;

/// The text form, one line per window, and the JSON form.
pub fn run(limits: &Limits, platform: &mut dyn Platform) -> Result<(String, Value), Error> {
    let windows = platform.windows()?;
    let chars = limits.snapshot_text_chars;
    let text = windows
        .iter()
        .map(|window| window_form::text(window, chars) + "\n")
        .collect();
    let list: Vec<Value> = windows
        .iter()
        .map(|window| window_form::json(window, chars))
        .collect();
    Ok((text, json!({ "windows": list })))
}
