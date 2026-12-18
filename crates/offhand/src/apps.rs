//! `offhand apps`: list the running apps that have a window.

use offhand_core::error::Error;
use offhand_core::platform::{App, Platform};
use serde_json::{Value, json};

use crate::window_form::quote;

/// The text form, one line per app, and the JSON form. A line is
/// `"name" pid <process id> windows <how many>`.
///
/// The name is what `--app` takes, so it is printed whole, never cut to
/// the length a snapshot cuts text to. It comes from the screen, so the
/// text form quotes it and writes a character that could forge a line or
/// hide as its escape; the JSON form holds it as it is.
pub fn run(platform: &mut dyn Platform) -> Result<(String, Value), Error> {
    let apps = platform.apps()?;
    let (mut text, mut list) = (String::new(), Vec::new());
    // Taken apart by field, so a new field stops the build here.
    for App { name, pid, windows } in &apps {
        let quoted = quote(name, usize::MAX);
        text.push_str(&format!("{quoted} pid {pid} windows {windows}\n"));
        list.push(json!({ "name": name, "pid": pid, "windows": windows }));
    }
    Ok((text, json!({ "apps": list })))
}
