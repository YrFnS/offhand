//! One window as `windows` and `observe` print it.

use offhand_core::perception::Bounds;
use offhand_core::platform::{Window, WindowHandle};
use offhand_core::text::{escape, is_invisible, is_unprintable, shorten};
use serde_json::{Value, json};

/// `handle "app" "title"`, then `focused` for the window that has the
/// keyboard. The app and the title come from the screen, so both are quoted.
pub fn text(window: &Window, max_chars: usize) -> String {
    let mut line = format!(
        "{} {} {}",
        window.handle.0,
        quote(&window.app, max_chars),
        quote(&window.title, max_chars)
    );
    if window.focused {
        line.push_str(" focused");
    }
    line
}

/// Every field of the window. It is taken apart by field, so a new field
/// stops the build here.
pub fn json(window: &Window, max_chars: usize) -> Value {
    let Window {
        handle: WindowHandle(handle),
        app,
        title,
        bounds:
            Bounds {
                x,
                y,
                width,
                height,
            },
        focused,
    } = window;
    json!({
        "handle": handle,
        "app": shorten(app, max_chars),
        "title": shorten(title, max_chars),
        "focused": focused,
        "bounds": { "x": x, "y": y, "width": width, "height": height },
    })
}

/// `text` cut to `max_chars` and put in quotes, with every character that
/// could end the quote, end the line or hide written as an escape.
// shortcut: a copy of the private `quote` behind core's snapshot text; call
// core's instead once it is public.
pub fn quote(text: &str, max_chars: usize) -> String {
    let mut quoted = String::from('"');
    for c in shorten(text, max_chars).chars() {
        match c {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            other if is_unprintable(other) || is_invisible(other) => {
                quoted.push_str(&escape(other));
            }
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
}
