//! One look at the session's window, as the loop takes it before each
//! reply of the model.

use super::words;
use crate::config::Limits;
use crate::perception::Filter;
use crate::platform::Platform;
use crate::session::{ChooseWindow, Session};

/// One look at the session's window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Look {
    /// The window, one line per element, as the model is shown it.
    Read(String),
    /// Why the window could not be read, as the model is shown it.
    Failed(String),
}

impl Look {
    /// What the model is shown of this look.
    pub(super) fn shown(&self) -> &str {
        match self {
            Self::Read(text) | Self::Failed(text) => text,
        }
    }
}

/// The window as the model is shown it: every element the session's limits
/// print, or why it cannot be read. A session with no window is given the
/// one `window` names first, and `app` is set to that window's app.
/// `number` is kept at the number of the session's current snapshot, which
/// only a read that worked moves on. After lines ran, `settle` is set and
/// the window is read once it has come to rest.
pub(super) fn look(
    session: &mut Session,
    platform: &mut dyn Platform,
    window: &mut ChooseWindow<'_>,
    limits: &Limits,
    number: &mut u64,
    app: &mut Option<String>,
    settle: bool,
) -> Look {
    if !session.bound() {
        let given = platform.windows().and_then(|windows| {
            let given = window(platform, windows)?;
            session.bind_to(&given)?;
            Ok(given.app)
        });
        match given {
            Ok(given) => *app = Some(given),
            Err(none) => return Look::Failed(words::unread(&none)),
        }
    }
    let read = if settle {
        (session.settle(platform)).map(|settled| (settled.number, settled.snapshot))
    } else {
        session.observe(platform)
    };
    let read = read.and_then(|(now, snapshot)| {
        *number = now;
        Ok(snapshot.view(&Filter::default(), limits)?.to_text())
    });
    match read {
        Ok(text) => {
            session.window_shown();
            Look::Read(text)
        }
        Err(error) => Look::Failed(words::unread(&error)),
    }
}
