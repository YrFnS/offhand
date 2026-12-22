//! The window a run is about: what the command line may name, and the one
//! a run on the agent's own desktop takes.

use offhand_core::desktop::Desktop;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::platform::{Platform, Window};

use crate::act_own;
use crate::args::Pick;

/// `invalid_args` for a run in `mode` on `desktop` whose window choice
/// cannot stand.
pub(super) fn named(pick: &Pick, mode: Mode, desktop: Desktop) -> Result<(), Error> {
    let message = match (mode, desktop, pick) {
        (Mode::Background | Mode::Drive, Desktop::Person, Pick::Keyboard) => format!(
            "{} mode acts on one window: name it with --window, --app or --title. The window \
             that has the keyboard is not taken for it, since that is as a rule the one this \
             command was typed in",
            mode.as_str()
        ),
        (Mode::Background | Mode::Drive, Desktop::Own, Pick::Handle(_)) => {
            "--window names a window that was listed before this run, and the agent's own \
             desktop is made for the run, so nothing listed a window of it: leave --window \
             out, and the run takes the window its `open` line brings, or the one --app or \
             --title names"
                .to_owned()
        }
        // A dry run acts on nothing, so it may read the window that has
        // the keyboard as `offhand observe` does.
        (
            Mode::DryRun,
            Desktop::Person | Desktop::Own,
            Pick::Keyboard | Pick::Handle(_) | Pick::App(_) | Pick::Title(_),
        )
        | (
            Mode::Background | Mode::Drive,
            Desktop::Person,
            Pick::Handle(_) | Pick::App(_) | Pick::Title(_),
        )
        | (
            Mode::Background | Mode::Drive,
            Desktop::Own,
            Pick::Keyboard | Pick::App(_) | Pick::Title(_),
        ) => return Ok(()),
    };
    Err(Error::new(ErrorCode::InvalidArgs, message))
}

/// The window a session on the agent's own desktop takes once that desktop
/// has one: the one `pick` names there, or with no name the only one. The
/// model chooses none: its `open` line opened an app, and this is asked
/// before each look until it answers.
pub(super) fn own_window(pick: &Pick, platform: &mut dyn Platform) -> Result<Window, Error> {
    let windows = platform.windows()?;
    match pick {
        Pick::Keyboard => match windows.as_slice() {
            [only] => Ok(only.clone()),
            [] => Err(Error::new(
                ErrorCode::StaleRef,
                "no window is on the agent's own desktop yet: an `open` line opens an app \
                 there, and a `wait` line after it gives a slow window time",
            )),
            [_, _, ..] => Err(Error::new(
                ErrorCode::InvalidArgs,
                "more than one window is on the agent's own desktop, and this run was told \
                 none by name: the person runs it again with --app or --title",
            )),
        },
        Pick::Handle(_) | Pick::App(_) | Pick::Title(_) => act_own::chosen(pick, platform, windows),
    }
}
