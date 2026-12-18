//! `offhand observe`: print a snapshot of one window. The MCP tool `observe`
//! chooses its window and prints its snapshot with the same two functions,
//! and gives its own advice when no one window can be chosen.

use offhand_core::config::Limits;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::{Filter, Snapshot};
use offhand_core::platform::{Platform, Window};
use serde_json::{Value, json};

use crate::args::{ObserveArgs, Pick};
use crate::window_form;

/// The text form and the JSON form of the window `args` choose, each with
/// the snapshot's mark: the first line of the text, and `mark` in the JSON.
/// `offhand act --snapshot` takes it. It is the mark of the whole window,
/// whatever the filters and the size cap print, and an element keeps its id
/// under them, so a ref from a filtered list is good for the same mark. It
/// is the mark of this window: the same elements in another have another.
pub fn run(
    args: &ObserveArgs,
    limits: &Limits,
    platform: &mut dyn Platform,
) -> Result<(String, Value), Error> {
    let window = choose(&args.pick, platform.windows()?, &COMMAND_LINE)?;
    let snapshot = Snapshot::from_tree(platform.snapshot(window.handle)?);
    let (text, mut data) = print(&window, &snapshot, &args.filter, limits)?;
    let mark = snapshot.mark(window.handle);
    let text = format!("snapshot {mark}\n{text}");
    data["mark"] = mark.into();
    Ok((text, data))
}

/// The text form, a line naming the window and then one line per element
/// `filter` keeps, and the JSON form.
pub fn print(
    window: &Window,
    snapshot: &Snapshot,
    filter: &Filter,
    limits: &Limits,
) -> Result<(String, Value), Error> {
    let view = snapshot.view(filter, limits)?;
    let chars = limits.snapshot_text_chars;
    let text = format!(
        "window {}\n{}",
        window_form::text(window, chars),
        view.to_text()
    );
    let data = json!({
        "window": window_form::json(window, chars),
        "snapshot": view.to_json(),
    });
    Ok((text, data))
}

/// What to do next when no one window could be chosen, in the words of the
/// entry point that shows it. Each is the end of a sentence, or empty.
pub struct Advice {
    /// When no window fits.
    pub none: &'static str,
    /// When several windows fit, after their handles.
    pub several: &'static str,
}

pub const COMMAND_LINE: Advice = Advice {
    none: "; `offhand windows` lists the open windows",
    several: "; choose one with --window",
};

/// The one window `pick` names. None or several is `invalid_args`, and the
/// message ends with `advice`.
pub fn choose(pick: &Pick, windows: Vec<Window>, advice: &Advice) -> Result<Window, Error> {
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
        (None, _) => format!("no window {asked}{}", advice.none),
        (Some(first), Some(second)) => {
            let handles: Vec<String> = [first, second]
                .into_iter()
                .chain(found)
                .map(|window| window.handle.0.to_string())
                .collect();
            format!(
                "more than one window {asked}: {}{}",
                handles.join(", "),
                advice.several
            )
        }
    };
    Err(Error::new(ErrorCode::InvalidArgs, message))
}

/// `text` with case folded away, the way core folds it for `--text`.
fn fold(text: &str) -> String {
    text.to_uppercase().to_lowercase()
}
