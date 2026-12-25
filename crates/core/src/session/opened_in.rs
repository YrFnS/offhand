//! Where an address went that `open` opened on the person's desktop.
//!
//! The browser chooses the window, and it may take one that another agent
//! works: that agent's page is behind a new one, and this session has no
//! window of its own to go on in. No system lets offhand choose, so what can
//! be done is to say it. Only while another agent works a window there, the
//! windows are looked at until one is new or comes to the front. When that is
//! one of the other agent's, or when none is and one of the other agent's has
//! another title than before, the line fails and names it. The address stays
//! opened.

use std::time::Duration;

use super::stop_key::StopKey;
use crate::config::Limits;
use crate::error::{Error, ErrorCode};
use crate::platform::{OpenTarget, Platform, Window, WindowHandle};
use crate::text::quote;

/// The rest between two looks at the windows.
const REST: Duration = Duration::from_millis(50);

/// The windows other agents work, each with the agent's name.
type Worked = Vec<(WindowHandle, String)>;

/// Opens `target`. `refused` after an address was opened in a window that
/// another agent works; an error of another code opened nothing.
pub(super) fn open(
    platform: &mut dyn Platform,
    target: &OpenTarget,
    limits: &Limits,
    stop_key: &mut StopKey,
    sleep: &mut dyn FnMut(Duration),
) -> Result<(), Error> {
    let worked = match (target, &stop_key.seat) {
        (OpenTarget::Address(_), Some(seat)) => {
            let display = platform.display_number();
            let worked = seat.worked_by_others(display, &mut |of| platform.made_by(of));
            worked.map_err(|error| {
                error.context(
                    "nothing was opened, since it cannot be told whether another agent works the \
                     window that would show it",
                )
            })?
        }
        (OpenTarget::Address(_) | OpenTarget::Folder(_) | OpenTarget::App(_), _) => Vec::new(),
    };
    if worked.is_empty() {
        return platform.open(target, limits.open_names);
    }
    let before = platform.windows()?;
    platform.open(target, limits.open_names)?;
    let mut left = Duration::from_millis(limits.settle_most_millis.min(limits.wait_millis).into());
    loop {
        // The address is opened: a list that fails now changes nothing.
        let Ok(now) = platform.windows() else {
            return Ok(());
        };
        match shows(&before, &now, &worked, left.is_zero()) {
            Shows::Theirs(window, agent) => {
                return Err(theirs(window, agent, limits.snapshot_text_chars));
            }
            Shows::Nobodys => return Ok(()),
            Shows::Nothing if left.is_zero() => return Ok(()),
            Shows::Nothing => {}
        }
        let rest = left.min(REST);
        stop_key.wait(platform, rest, sleep)?;
        left -= rest;
    }
}

/// What the windows show of an address that was opened.
enum Shows<'a> {
    /// It went into this window, which this agent works.
    Theirs(&'a Window, &'a str),
    /// It went into a window that no other agent works.
    Nobodys,
    Nothing,
}

/// What `now` shows beside `before`. A new title alone may be the other
/// agent's own doing, so in a window behind it counts only `late`.
fn shows<'a>(before: &[Window], now: &'a [Window], worked: &'a Worked, late: bool) -> Shows<'a> {
    let was = |window: &Window| before.iter().find(|old| old.handle == window.handle);
    let agent = |window: &Window| {
        let mut worked = worked.iter();
        (worked.find(|(handle, _)| *handle == window.handle)).map(|(_, agent)| &**agent)
    };
    let came = |window: &&Window| was(window).is_none_or(|old| window.focused && !old.focused);
    // One that is new behind another, too.
    let came: Vec<&Window> = now.iter().filter(came).collect();
    if let Some((window, agent)) = came
        .iter()
        .find_map(|window| Some((*window, agent(window)?)))
    {
        return Shows::Theirs(window, agent);
    }
    if !came.is_empty() {
        return Shows::Nobodys;
    }
    let renamed = |window: &&Window| {
        (window.focused || late) && was(window).is_some_and(|old| old.title != window.title)
    };
    let mut renamed = now.iter().filter(renamed);
    renamed
        .find_map(|window| Some(Shows::Theirs(window, agent(window)?)))
        .unwrap_or(Shows::Nothing)
}

fn theirs(window: &Window, agent: &str, chars: usize) -> Error {
    let (app, title) = (quote(&window.app, chars), quote(&window.title, chars));
    Error::new(
        ErrorCode::Refused,
        format!(
            "the address was opened, and by what the windows show it went into the window {} \
             {app} {title}, which {agent} works: the browser chooses, and offhand cannot. Do not \
             open it again. That agent finds a page it did not open, so tell the person",
            window.handle.0
        ),
    )
}
