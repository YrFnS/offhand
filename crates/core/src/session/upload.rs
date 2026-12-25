//! `upload "file"`: names one file of the person's in the dialog that asks
//! for it, as a web page's file button opens one, and confirms the dialog.
//!
//! Whatever page or app has asked gets the whole file, so the person is asked
//! about each, in every mode and on both desktops: which file, which app, and
//! what its window is called, which for a page in a browser is the page's own
//! title. The path has to be whole and that of a file that is there; it is
//! read again after the yes, and so is the dialog, which has to be the very
//! one the person was asked about.
//!
//! No key and no click is posted on Windows: the platform writes the name into
//! the dialog and presses its button, as an accessibility action would. A
//! dialog that saves is not filled: this line hands a file over and writes
//! none.

use std::fs;
use std::path::Path;
use std::time::Duration;

use super::batch::Session;
use super::own_desktop::no_window;
use crate::actions::Command;
use crate::config::Limits;
use crate::error::{Error, ErrorCode};
use crate::platform::{Platform, WindowHandle};
use crate::safety::{self, Decision};
use crate::text::{quote, quote_shown};

/// The rest between two looks at whether the dialog has closed.
const REST: Duration = Duration::from_millis(50);

/// What an `upload` line is about to do, as it was when the line came up.
#[derive(Debug)]
pub(super) struct Uploading {
    path: String,
    /// The session's window, and the dialog of it.
    window: WindowHandle,
    dialog: WindowHandle,
    /// The app that gets the file, and what the window is called.
    app: String,
    title: String,
}

impl Uploading {
    /// What the safety gate says of it: never yes by itself.
    pub fn decision(&self, chars: usize) -> Decision {
        let (app, title) = (quote(&self.app, chars), quote(&self.title, chars));
        let why = safety::uploads(&self.path);
        Decision::Confirm(format!("{why}, to {app}, whose window is called {title}"))
    }
}

fn invalid(path: &str, why: &str) -> Error {
    Error::new(
        ErrorCode::InvalidCommand,
        format!(
            "`upload` cannot take {}: {why}. It takes the whole path of one file",
            quote_shown(path, usize::MAX)
        ),
    )
}

/// Fails unless `path` is the whole path of a file that is there, on a disk
/// of this computer as far as its spelling says: a look at a path that starts
/// with two slashes can sign in to the computer it names.
fn is_file(path: &str) -> Result<(), Error> {
    if path.starts_with("\\\\") || path.starts_with("//") {
        return Err(invalid(path, "it names a file on another computer"));
    }
    // A name in a dialog that holds a quotation mark is several names, and
    // one with a colon past the drive is another stream of the file.
    let strange = |c: char| c.is_control() || c == '"';
    let stream = path.chars().nth(1) == Some(':') && path.chars().skip(2).any(|c| c == ':');
    if path.contains(strange) || stream {
        return Err(invalid(path, "it holds a character no file's name has"));
    }
    if !Path::new(path).is_absolute() {
        return Err(invalid(path, "it is no whole path"));
    }
    match fs::metadata(path) {
        Ok(found) if found.is_file() => Ok(()),
        Ok(_) => Err(invalid(path, "it is a folder")),
        Err(error) => Err(invalid(path, &format!("it cannot be read ({error})"))),
    }
}

impl Session {
    /// What `command` hands over, if it is an `upload` line: `invalid_command`
    /// for a path that is no file's, and `refused` while no dialog of the
    /// session's window asks for one.
    pub(super) fn uploading(
        &self,
        platform: &mut dyn Platform,
        command: &Command,
    ) -> Result<Option<Uploading>, Error> {
        let Command::Upload { path } = command else {
            return Ok(None);
        };
        is_file(path)?;
        let window = self.window.ok_or_else(no_window)?;
        let dialog = platform.file_dialog(window, None)?.ok_or_else(none_asks)?;
        let listed = platform.windows()?;
        let named = listed.into_iter().find(|listed| listed.handle == window);
        let (app, title) = named.map_or_else(
            || (String::new(), String::new()),
            |named| (named.app, named.title),
        );
        Ok(Some(Uploading {
            path: path.clone(),
            window,
            dialog,
            app,
            title,
        }))
    }
}

fn none_asks() -> Error {
    Error::new(
        ErrorCode::Refused,
        "no dialog of the session's window asks for a file, so none was handed over. Click what \
         opens one first (a page's file button), and give it a moment",
    )
}

/// Hands the file over once more looked at, and waits until the dialog has
/// closed, for `limits.settle_most_millis` at most. `wait` sleeps and looks
/// whether the person stopped or paused the session.
pub(super) fn perform(
    platform: &mut dyn Platform,
    uploading: &Uploading,
    limits: &Limits,
    wait: &mut dyn FnMut(&mut dyn Platform, Duration) -> Result<(), Error>,
) -> Result<(), Error> {
    let Uploading {
        path,
        window,
        dialog,
        ..
    } = uploading;
    is_file(path)?;
    if platform.file_dialog(*window, None)? != Some(*dialog) {
        return Err(Error::new(
            ErrorCode::StaleRef,
            "the dialog that asked for a file is gone or is another one now, so the file was not \
             handed over",
        ));
    }
    platform.file_dialog(*window, Some(path))?;
    let mut time = Duration::from_millis(limits.settle_most_millis.min(limits.wait_millis).into());
    loop {
        // A window that closed with its dialog took the file or not: the
        // next reading shows it.
        match platform.file_dialog(*window, None) {
            Ok(now) if now == Some(*dialog) => {}
            Ok(_) => return Ok(()),
            Err(gone) if gone.code == ErrorCode::StaleRef => return Ok(()),
            Err(error) => return Err(error),
        }
        if time.is_zero() {
            return Err(Error::new(
                ErrorCode::Refused,
                "the file was named in the dialog, and the dialog is still open: it may say what \
                 it does not take. Observe again",
            ));
        }
        let rest = time.min(REST);
        wait(platform, rest)?;
        time -= rest;
    }
}
