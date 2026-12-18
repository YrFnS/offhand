//! `offhand observe`: print a snapshot of one window.

use offhand_core::config::Limits;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Snapshot;
use offhand_core::platform::{Platform, Window};
use serde_json::{Value, json};

use crate::args::{ObserveArgs, Pick};
use crate::window_form;

/// The text form, a line naming the window and then one line per element,
/// and the JSON form.
pub fn run(
    args: &ObserveArgs,
    limits: &Limits,
    platform: &mut dyn Platform,
) -> Result<(String, Value), Error> {
    let window = choose(&args.pick, platform.windows()?)?;
    let snapshot = Snapshot::from_tree(platform.snapshot(window.handle)?);
    let view = snapshot.view(&args.filter, limits)?;
    let chars = limits.snapshot_text_chars;
    let text = format!(
        "window {}\n{}",
        window_form::text(&window, chars),
        view.to_text()
    );
    let data = json!({
        "window": window_form::json(&window, chars),
        "snapshot": view.to_json(),
    });
    Ok((text, data))
}

/// The one window `pick` names. None or several is `invalid_args`.
fn choose(pick: &Pick, windows: Vec<Window>) -> Result<Window, Error> {
    let fits = |window: &Window| match pick {
        Pick::Keyboard => window.focused,
        Pick::Handle(handle) => window.handle == *handle,
        Pick::App(name) => fold(&window.app) == fold(name),
        Pick::Title(text) => fold(&window.title).contains(&fold(text)),
    };
    let asked = match pick {
        Pick::Keyboard => "has the keyboard".to_owned(),
        Pick::Handle(handle) => format!("has the handle {}", handle.0),
        Pick::App(name) => format!("belongs to the app `{name}`"),
        Pick::Title(text) => format!("has `{text}` in its title"),
    };
    let mut found = windows.into_iter().filter(fits);
    let message = match (found.next(), found.next()) {
        (Some(window), None) => return Ok(window),
        (None, _) => format!("no window {asked}; `offhand windows` lists the open windows"),
        (Some(first), Some(second)) => {
            let handles: Vec<String> = [first, second]
                .into_iter()
                .chain(found)
                .map(|window| window.handle.0.to_string())
                .collect();
            format!(
                "more than one window {asked}: {}; choose one with --window",
                handles.join(", ")
            )
        }
    };
    Err(Error::new(ErrorCode::InvalidArgs, message))
}

/// `text` with case folded away, the way core folds it for `--text`.
fn fold(text: &str) -> String {
    text.to_uppercase().to_lowercase()
}
