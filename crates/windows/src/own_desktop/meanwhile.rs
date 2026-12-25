//! Whether a window opened on the person's desktop while lines acted on the
//! agent's own, where none opened.
//!
//! An app on the agent's own desktop can bring a window to the person's. The
//! case that was seen: some file managers replace Windows' own dialog for a
//! file's name with a window of theirs, and Windows starts that program on
//! the person's desktop, whichever desktop the app that asked is on. The app
//! then waits behind a window that no agent sees, its own window shows no
//! change, and an agent that tries again adds one more in front of the
//! person.
//!
//! Nothing says which app a window of another program was opened for. So
//! what is looked at is what can be seen: the windows of both desktops,
//! before the first line that acts and once the batch has run. When the person's desktop has a new one and the agent's
//! own has none, the caller is told that this may be such a window. The
//! person may as well have opened it, and the note says so. It names no app
//! and no title, since those are the person's.
//!
//! A program takes seconds to start, which is often longer than a batch, so
//! what was there before is kept for the next batch too, for `LATE`.

use std::time::{Duration, Instant};

use offhand_core::error::Error;
use windows::Win32::Foundation::HWND;

use super::OwnDesktop;
use crate::open::{failed, on_shell_thread};
use crate::platform::WindowsPlatform;
use crate::window_list;

/// How long after a line acted a new window may still be of its doing.
// shortcut: a constant, since a longer one takes more of the person's own
// windows for one and a shorter one misses a slow program; make it a setting
// when somebody meets either.
const LATE: Duration = Duration::from_secs(15);

/// What the caller is told.
const NOTE: &str = "a window opened on the person's desktop meanwhile, and none on this one. If \
     a line asked an app for a file's name, it may be the file dialog: some file managers show \
     a window of their own in its place, and always there. Do not send the line again: ask the \
     person to answer or close it. It may also be one that they opened themselves";

/// A window by its handle and the process that made it: Windows gives the
/// handle of a closed one to a new one.
pub(crate) type Made = (usize, u32);

/// The windows of both desktops before a line acted.
pub(crate) struct Before {
    at: Instant,
    /// Whether a line acted since a batch was last answered.
    acted: bool,
    was: Windows,
}

/// Windows of the agent's own desktop (`here`) and of the person's (`there`).
#[derive(Debug, Default)]
pub(crate) struct Windows {
    pub(crate) here: Vec<Made>,
    pub(crate) there: Vec<Made>,
}

impl Windows {
    /// All there are, hidden ones too: one that is only shown again, as when
    /// the person turns to another virtual desktop, did not open. The
    /// person's are read from a thread started for it, which is on their
    /// desktop (see `own_desktop`'s note on threads).
    fn all(own: &OwnDesktop, timeout: Duration) -> Result<Self, Error> {
        let every = |desktop| {
            let windows = window_list::top_level(desktop).map_err(|error| unlisted(&error))?;
            Ok(windows.into_iter().map(made).collect())
        };
        Ok(Self {
            here: every(Some(own.handle()))?,
            there: on_shell_thread(timeout, move || every(None))?,
        })
    }

    /// Those that show: here any, a dialog of an app too, and there the ones
    /// a person could switch to, without offhand's own.
    fn shown(own: &OwnDesktop, timeout: Duration) -> Result<Self, Error> {
        let here = window_list::top_level(Some(own.handle())).map_err(|error| unlisted(&error))?;
        let here = here.into_iter().filter(|at| window_list::shown(*at));
        let there = on_shell_thread(timeout, || {
            let listed = window_list::made(None).map_err(|error| unlisted(&error))?;
            let listed = listed.into_iter();
            Ok(listed
                .map(|(at, by)| (at.handle.0 as usize, by.process))
                .collect())
        })?;
        let here = here.map(made).collect();
        Ok(Self { here, there })
    }
}

fn unlisted(error: &windows::core::Error) -> Error {
    failed("list the windows opened", error)
}

fn made(window: HWND) -> Made {
    (window.0 as usize, window_list::process(window))
}

/// Where a window came between two looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Came {
    /// To the agent's own desktop, where what a line brings belongs, and
    /// maybe to the person's as well.
    Here,
    /// To the person's alone.
    There,
    Nowhere,
}

pub(crate) fn came(was: &Windows, now: &Windows) -> Came {
    let new = |was: &[Made], now: &[Made]| now.iter().any(|window| !was.contains(window));
    if new(&was.here, &now.here) {
        Came::Here
    } else if new(&was.there, &now.there) {
        Came::There
    } else {
        Came::Nowhere
    }
}

impl OwnDesktop {
    /// Looks at the windows before a line acts, unless the ones before an
    /// earlier line are still what a late window is told by. A look that
    /// fails stops no line: nothing is said then.
    pub(crate) fn acts(&self, timeout: Duration) {
        let mut before = self.before.borrow_mut();
        if let Some(before) = before
            .as_mut()
            .filter(|before| before.acted || before.at.elapsed() <= LATE)
        {
            before.acted = true;
            return;
        }
        let was = Windows::all(self, timeout).ok();
        *before = was.map(|was| Before {
            at: Instant::now(),
            acted: true,
            was,
        });
    }

    /// What the caller of a batch is told of this desktop, once (see
    /// `Platform::notes`).
    pub(crate) fn noted(&self, timeout: Duration) -> Vec<String> {
        let mut notes = self.notes.take();
        let before = self.before.take();
        let Some(before) = before.filter(|before| before.acted || before.at.elapsed() <= LATE)
        else {
            return notes;
        };
        match Windows::shown(self, timeout).map(|now| came(&before.was, &now)) {
            Ok(Came::There) => notes.push(NOTE.to_owned()),
            Ok(Came::Nowhere) => {
                let kept = Before {
                    acted: false,
                    ..before
                };
                *self.before.borrow_mut() = Some(kept);
            }
            Ok(Came::Here) | Err(_) => {}
        }
        notes
    }
}

impl WindowsPlatform {
    /// `OwnDesktop::acts`, for a platform that has such a desktop.
    pub(crate) fn before_acting(&self) {
        if let Some(own) = &self.own {
            own.acts(self.timeout);
        }
    }
}
