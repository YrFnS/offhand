//! `offhand act` on the agent's own desktop.
//!
//! That desktop is made for the run and ends with it, and its apps with
//! it. So it starts empty, and no `offhand observe` or `offhand windows`
//! showed a window of it: there is no mark to hand back and no handle to
//! name. The lines open the app themselves. The first lines, as far as they
//! need no window (`open`, `wait`, `confirm`), run in a session that has
//! none; then the window `--app` or `--title` names is chosen among those
//! of that desktop and observed, and the rest of the lines run on it.
//!
//! A ref in those lines is from no snapshot the caller was shown, so it is
//! theirs to know. A caller that must see the window first uses the MCP
//! server, whose desktop lasts as long as the server does.

use std::io::Read;

use offhand_core::actions::Command;
use offhand_core::config::Config;
use offhand_core::desktop::{Desktop, Shown};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{Platform, Window};
use offhand_core::session::{BatchResult, Session, Stop, by_name, looks, needs_no_window};
use offhand_core::text::printable;
use serde_json::Value;

use crate::args::{ActArgs, Pick};
use crate::observe::{Advice, choose_opened};

/// What to do when the window named is not on that desktop, or two are.
pub const ADVICE: Advice = Advice {
    none: " on the agent's own desktop; an `open` line opens its app there, and a `wait` line \
           after it gives a slow window time",
    several: "; name one by its title with --title",
};

/// The one window among `windows`, those of that desktop, that `pick` names.
pub fn chosen(pick: &Pick, platform: &dyn Platform, windows: Vec<Window>) -> Result<Window, Error> {
    choose_opened(pick, platform, windows, &ADVICE)
}

/// `invalid_args` for the options that name a window something showed
/// before the run: nothing did.
pub fn check(args: &ActArgs) -> Result<(), Error> {
    let option = match (&args.pick, &args.snapshot) {
        (Pick::Keyboard | Pick::Handle(_) | Pick::App(_) | Pick::Title(_), Some(_)) => "--snapshot",
        (Pick::Handle(_), None) => "--window",
        (Pick::Keyboard | Pick::App(_) | Pick::Title(_), None) => return Ok(()),
    };
    Err(Error::new(
        ErrorCode::InvalidArgs,
        format!(
            "{option} names a window that was shown before this run, and the agent's own \
             desktop is made for the run, so nothing showed a window of it: leave {option} \
             out, open the app with an `open` line, and name its window with --app or --title"
        ),
    ))
}

/// `offhand act` on the desktop asked for: the run's result as it is
/// printed, and whether a line stopped the batch. `make` gives the platform
/// when a real mode asks for one and says whether the person is shown the
/// agent's own desktop: `this_os::watched`, or a test's. When they were to
/// be shown it and are not, the result says so (see `unseen`): `make` could
/// not make the watch window, or the platform, asked once the lines have
/// run, says it is lost.
pub fn run_watched(
    args: &ActArgs,
    desktop: Option<Desktop>,
    stdin: &mut dyn Read,
    make: impl FnOnce(&Config, Desktop) -> Result<(Box<dyn Platform>, Option<Shown>), Error>,
) -> (Result<(String, Value), Error>, bool) {
    let (mut held, mut shown) = (None, None);
    let result = crate::act::run_on(args, desktop, stdin, |config, desktop| {
        let (platform, watch) = make(config, desktop)?;
        shown = watch;
        Ok(held.insert(platform).as_mut())
    });
    // What is true of the watch window now, at the end of the run.
    let shown = shown
        .zip(held.as_mut())
        .map(|(shown, platform)| shown.now(platform.shown_to_person()));
    let stopped = result.as_ref().is_ok_and(crate::act::Outcome::stopped);
    let printed = |outcome: crate::act::Outcome| (outcome.to_text(), outcome.to_json());
    let result = result.map(|outcome| unseen(shown.as_ref(), printed(outcome)));
    (result, stopped)
}

/// A run's result, as text and as JSON, with one sentence more when the
/// person was to be shown the agent's own desktop and was not: the watch
/// window could not be made, or was lost by the end of the run. It is the
/// last line of the text, and `watch` in the JSON. The run went on unseen,
/// and says so. The JSON of every run on that desktop has `watched`: whether
/// the person was shown it, which one with the watch window turned off tells
/// too. Any other result is as it was.
pub fn unseen(shown: Option<&Shown>, (mut text, mut data): (String, Value)) -> (String, Value) {
    if let Some(shown) = shown {
        data["watched"] = Value::from(*shown == Shown::Yes);
    }
    match shown {
        Some(failed @ (Shown::Failed(_) | Shown::Lost)) => {
            let said = failed.said();
            text.push_str(&printable(&said));
            text.push('\n');
            data["watch"] = Value::from(said);
        }
        Some(Shown::Yes | Shown::AtFirstOpen | Shown::Off) | None => {}
    }
    (text, data)
}

/// Runs `batch` in `session`, which has no window yet, on `platform`,
/// which is the one made for that desktop. The result counts the lines of
/// the whole batch, and says of the screen what the lines on the window
/// saw.
pub fn run(
    session: &mut Session,
    platform: &mut dyn Platform,
    pick: &Pick,
    batch: &[Command],
) -> Result<BatchResult, Error> {
    let opening = batch
        .iter()
        .take_while(|line| needs_no_window(line))
        .count();
    let (opening, rest) = batch.split_at(opening);
    // Before anything is opened: the lines that follow need a window, and
    // none has the keyboard there, so it is named.
    let named = match pick {
        Pick::App(_) | Pick::Title(_) => true,
        Pick::Keyboard | Pick::Handle(_) => false,
    };
    if !rest.is_empty() && !named {
        return Err(Error::new(
            ErrorCode::InvalidArgs,
            "on the agent's own desktop no window has the keyboard: name the window the lines \
             act on with --app or --title, after an `open` line that opens its app",
        ));
    }
    let mut choose = |platform: &dyn Platform, windows| chosen(pick, platform, windows);
    // Lines that call their elements by name wait for the window too.
    if by_name(batch) {
        return session.run_opening(platform, 0, batch, &mut choose);
    }
    let opened = session.run_opening(platform, 0, opening, &mut choose)?;
    if opened.stopped.is_some() || rest.is_empty() {
        return Ok(BatchResult {
            dropped: opened.dropped + rest.len(),
            ..opened
        });
    }
    if rest.iter().any(looks) {
        // It is in the window the last `open` brought that they look.
        session.take_opened(platform, &mut choose)?;
    } else {
        // shortcut: the window must be there when the opening lines end; an
        // app that shows its window later needs a `wait` line after its `open`.
        let windows = platform.windows()?;
        session.bind_to(&chosen(pick, platform, windows)?)?;
    }
    let (number, _) = session.observe(platform)?;
    let ran = session.run_opening(platform, number, rest, &mut choose)?;
    Ok(BatchResult {
        done: opening.len() + ran.done,
        clips: Box::new(opened.clips.then(opening.len(), *ran.clips)),
        stopped: ran.stopped.map(|stop| Stop {
            line: opening.len() + stop.line,
            error: stop.error,
        }),
        notes: [opened.notes, ran.notes].concat().into(),
        ..ran
    })
}
