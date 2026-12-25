//! `offhand observe`: print a snapshot of one window, and write a picture of
//! it when asked. The MCP tool `observe` chooses its window and prints its
//! snapshot with the same two functions, and gives its own advice when no
//! one window can be chosen.

use offhand_core::config::{Config, Limits};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::{Filter, Snapshot, surfaces_json, surfaces_named};
use offhand_core::platform::{CaptureTarget, Platform, Window};
use offhand_core::text::{fold, printable};
use serde_json::{Value, json};

use crate::args::{ObserveArgs, Pick};
use crate::{screenshot, window_form};

pub mod whole;
#[cfg(test)]
mod whole_tests;

/// What `offhand observe` prints.
pub struct Observed {
    pub text: String,
    pub data: Value,
    /// A picture was asked for and no file holds it. The snapshot is printed
    /// all the same.
    pub no_picture: bool,
}

impl Observed {
    /// How the command ends: with 1 when a picture was asked for and not
    /// written, as `offhand screenshot` does when it writes no picture.
    pub fn exit_code(&self) -> u8 {
        u8::from(self.no_picture)
    }
}

/// The text form and the JSON form of the window `args` choose, each with
/// the snapshot's mark: the first line of the text, and `mark` in the JSON.
/// `offhand act --snapshot` takes it. It is the mark of the whole window,
/// whatever the filters and the size cap print, and an element keeps its id
/// under them, so a ref from a filtered list is good for the same mark. It
/// is the mark of this window: the same elements in another have another.
///
/// With `--screenshot` the window's picture is written after the snapshot
/// is read. The text ends with what `offhand screenshot` prints of a
/// picture, and the JSON holds the same fields; when no picture was written
/// the text ends with a line that starts `no picture`, and the JSON holds
/// the error as `no_picture`.
pub fn run(
    args: &ObserveArgs,
    config: &Config,
    platform: &mut dyn Platform,
) -> Result<Observed, Error> {
    let text_of = whole::asked(&args.filter)?;
    let window = choose(&args.pick, platform.windows()?, &COMMAND_LINE)?;
    // As a session reads it, with the windows it owns: `act` checks the mark.
    let snapshot = Snapshot::read(platform, window.handle)?;
    let limits = &config.limits;
    let (text, mut data) = match text_of {
        Some(place) => {
            let rest = whole::rest(platform, &snapshot, place, limits)?;
            whole::print(&window, &rest, limits)
        }
        None => print(&window, &snapshot, &args.filter, limits)?,
    };
    let mark = snapshot.mark(window.handle, platform.made_by(window.handle));
    let mut text = format!("snapshot {mark}\n{text}");
    data["mark"] = mark.into();
    let numbered = args
        .numbers
        .then(|| snapshot.numbered(&args.filter, limits));
    let numbered = numbered.transpose()?;
    let picture = args.screenshot.as_deref().map(|out| {
        let to = (out, numbered.as_deref());
        screenshot::save(CaptureTarget::Window(window.handle), to, config, platform)
    });
    let no_picture = matches!(picture, Some(Err(_)));
    match picture {
        None => {}
        Some(Ok((lines, fields))) => {
            text += &lines;
            for (name, field) in fields.as_object().into_iter().flatten() {
                data[name.as_str()] = field.clone();
            }
        }
        Some(Err(error)) => {
            let code = error.code.as_str();
            text += &format!("no picture: {code}: {}\n", printable(&error.message));
            data["no_picture"] = json!({ "code": code, "message": error.message });
        }
    }
    Ok(Observed {
        text,
        data,
        no_picture,
    })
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
    let surfaces = snapshot.surfaces();
    let open = match surfaces_named(&surfaces, chars) {
        Some(open) => format!("open in it: {open}\n"),
        None if filter.surfaces => "open in it: no menu, dialog or popover\n".to_owned(),
        None => String::new(),
    };
    let text = format!(
        "window {}\n{open}{}",
        window_form::text(window, chars),
        view.to_text()
    );
    let mut data = json!({
        "window": window_form::json(window, chars),
        "snapshot": view.to_json(),
    });
    if filter.surfaces || !surfaces.is_empty() {
        data["surfaces"] = surfaces_json(&surfaces, chars);
    }
    Ok((text, data))
}

/// What to do next when no one window could be chosen, in the words of the
/// entry point that shows it. Each is the end of a sentence, or empty.
pub struct Advice<'a> {
    /// When no window fits.
    pub none: &'a str,
    /// When several windows fit, after their handles.
    pub several: &'a str,
}

pub const COMMAND_LINE: Advice<'static> = Advice {
    none: "; `offhand windows` lists the open windows",
    several: "; choose one with --window",
};

/// `choose` for a window of the agent's own desktop. An app there also goes
/// by the name `open` started it by, which is the one the caller knows, when
/// no window's app has that very name (`Platform::started`).
pub fn choose_opened(
    pick: &Pick,
    platform: &dyn Platform,
    windows: Vec<Window>,
    advice: &Advice,
) -> Result<Window, Error> {
    match opened_as(pick, platform, &windows) {
        Some(opened) => choose(&opened, windows, advice),
        None => choose(pick, windows, advice),
    }
}

/// The app that `pick` names by the name `open` started it by, when one of
/// `windows` is of it and none of an app with that very name.
pub fn opened_as(pick: &Pick, platform: &dyn Platform, windows: &[Window]) -> Option<Pick> {
    let listed = |app: &str| windows.iter().any(|window| fold(&window.app) == fold(app));
    match pick {
        Pick::App(name) if !listed(name) => {
            let app = platform.started(Some(name))?.app;
            listed(&app).then_some(Pick::App(app))
        }
        Pick::Keyboard | Pick::Handle(_) | Pick::App(_) | Pick::Title(_) => None,
    }
}

/// Whether `pick` names `window`.
pub fn fits(pick: &Pick, window: &Window) -> bool {
    match pick {
        Pick::Keyboard => window.focused,
        Pick::Handle(handle) => window.handle == *handle,
        Pick::App(name) => fold(&window.app) == fold(name),
        Pick::Title(text) => fold(&window.title).contains(&fold(text)),
    }
}

/// The one window `pick` names. None or several is `invalid_args`, and the
/// message ends with `advice`.
pub fn choose(pick: &Pick, windows: Vec<Window>, advice: &Advice) -> Result<Window, Error> {
    let asked = match pick {
        Pick::Keyboard => "has the keyboard".to_owned(),
        Pick::Handle(handle) => format!("has the handle {}", handle.0),
        Pick::App(name) => format!("belongs to the app `{name}`"),
        Pick::Title(text) => format!("has `{text}` in its title"),
    };
    let mut found = windows.into_iter().filter(|window| fits(pick, window));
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
