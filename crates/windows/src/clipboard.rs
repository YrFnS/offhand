//! The person's clipboard on Windows, read and written whole.
//!
//! Every program of a window station shares one clipboard, so a desktop of the
//! agent's own has the person's. One program at a time has it open, and an app
//! may be asked for what it only promised to put there. Either can hold a
//! caller up for as long as another program likes. So each piece of work runs
//! on a thread of its own (`run`), and the caller stops waiting once one
//! request to an app has had its time.
//!
//! A `put` may be what the caller stopped waiting for, just after Windows
//! emptied the clipboard. Its thread knows, as nobody takes its answer, and
//! puts what was kept back before it closes the clipboard.

use std::sync::Arc;
use std::sync::mpsc::{RecvTimeoutError, SyncSender, sync_channel};
use std::thread;
use std::time::Duration;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{Clipboard, Held};

pub(crate) mod forms;
#[cfg(test)]
mod forms_tests;
pub(crate) mod opened;

use forms::{Form, Marks};
use opened::Opened;

/// The most bytes of what the person has there that are kept, in all its
/// forms together.
const KEPT_MOST: usize = 64 * 1024 * 1024;

/// The clipboard, as one platform uses it.
pub(crate) struct WindowsClipboard {
    /// The longest one piece of work is waited for.
    request: Duration,
    /// What `keep` took aside.
    kept: Option<Arc<Vec<Form>>>,
    /// The stamp of the text `put` put there, which it marked as nothing to
    /// be kept by other programs.
    own: Option<u64>,
    /// The stamp of what was there when `give_back` last failed. While it
    /// stays, `kept` is still what the person had, and a newer one says that
    /// somebody copied since.
    owed: Option<u64>,
}

impl WindowsClipboard {
    pub(crate) const fn new(request: Duration) -> Self {
        Self {
            request,
            kept: None,
            own: None,
            owed: None,
        }
    }

    /// Whether what is there is marked as nothing to be read, by anybody but
    /// this program.
    fn secret(&self) -> Result<bool, Error> {
        let marks = Marks::new();
        if self.own == Some(stamp()) {
            return Ok(false);
        }
        if marks.shut_out() {
            return Ok(true);
        }
        if !marks.history() {
            return Ok(false);
        }
        self.run(move |opened| Ok(marks.kept_out_of_history(&opened)))
    }

    /// Runs `work` with the clipboard open, on a thread of its own.
    fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(Opened) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Error> {
        self.answered(move |request, answer| {
            _ = answer.send(Opened::within(request).and_then(work));
        })
    }

    /// The answer of `work`, which has the clipboard closed once it returns.
    fn answered<T: Send + 'static>(
        &self,
        work: impl FnOnce(Duration, &Answer<T>) + Send + 'static,
    ) -> Result<T, Error> {
        // No room in it: an answer that nobody takes is one that `work` hears
        // of.
        let (answer, answers) = sync_channel(0);
        // Less than the whole wait, so that a clipboard which does not open is
        // what the caller is told.
        let request = self.request.mul_f32(0.75);
        let thread = thread::Builder::new()
            .name("clipboard".into())
            .spawn(move || work(request, &answer))
            .map_err(|error| Error::new(ErrorCode::Io, format!("no thread: {error}")))?;
        match answers.recv_timeout(request) {
            Ok(answer) => {
                _ = thread.join();
                answer
            }
            Err(RecvTimeoutError::Timeout) => Err(Error::new(
                ErrorCode::Io,
                "the program that has the clipboard did not let go of it in time",
            )),
            Err(RecvTimeoutError::Disconnected) => {
                Err(Error::new(ErrorCode::Io, "the clipboard could not be used"))
            }
        }
    }
}

/// Where a piece of work leaves its answer.
type Answer<T> = SyncSender<Result<T, Error>>;

/// Another number once anything there changed.
fn stamp() -> u64 {
    opened::sequence().into()
}

/// Puts `forms` there in place of what is there, or gives back `before` when
/// nobody waits for that any more.
fn replace(
    request: Duration,
    answer: &Answer<()>,
    (forms, before): (&[Form], Option<Arc<Vec<Form>>>),
) {
    let mut opened = match Opened::within(request) {
        Ok(opened) => opened,
        Err(error) => {
            _ = answer.send(Err(error));
            return;
        }
    };
    let put = opened.replace(forms);
    if answer.send(put).is_err()
        && let Some(before) = before
    {
        _ = opened.replace(&before);
    }
}

impl Clipboard for WindowsClipboard {
    fn held(&mut self) -> Result<Held, Error> {
        Ok(Held {
            stamp: stamp(),
            text: opened::has(forms::TEXT),
            secret: self.secret()?,
        })
    }

    fn text(&mut self, most: usize) -> Result<String, Error> {
        if self.secret()? {
            return Err(refused("what is on the clipboard is marked as a secret"));
        }
        self.run(move |opened| {
            let units = opened
                .bytes(forms::TEXT, KEPT_MOST)?
                .ok_or_else(|| refused("the clipboard holds no text"))?;
            Ok(forms::read(&units).chars().take(most).collect())
        })
    }

    fn keep(&mut self) -> Result<(), Error> {
        let owed = self.owed.take();
        if self.kept.is_some() && owed == Some(stamp()) {
            return Ok(());
        }
        let marks = Marks::new();
        let kept = self.run(move |opened| forms::all(&opened, marks, KEPT_MOST))?;
        self.kept = Some(Arc::new(kept));
        Ok(())
    }

    fn put(&mut self, text: &str) -> Result<(), Error> {
        let forms = if text.is_empty() {
            Vec::new()
        } else {
            forms::of(text, Marks::new())
        };
        let before = self.kept.clone();
        self.own = None;
        self.answered(move |request, answer| replace(request, answer, (&forms, before)))?;
        self.own = Some(stamp());
        Ok(())
    }

    /// What was kept is forgotten only once it is there again, so a clipboard
    /// that another program had open just now is given back when the platform
    /// ends.
    fn give_back(&mut self, leave: bool) -> Result<(), Error> {
        if let Some(forms) = self.kept.clone().filter(|_| !leave) {
            self.own = None;
            self.answered(move |request, answer| replace(request, answer, (&forms, None)))
                .map_err(|error| {
                    self.owed = Some(stamp());
                    Error::new(
                        error.code,
                        format!("it was not put back: {}", error.message),
                    )
                })?;
        }
        (self.kept, self.owed) = (None, None);
        Ok(())
    }
}

impl Drop for WindowsClipboard {
    /// However the platform ends, a panic included.
    fn drop(&mut self) {
        let newer = self.owed.is_some_and(|owed| owed != stamp());
        _ = self.give_back(newer);
    }
}

fn refused(why: &str) -> Error {
    Error::new(ErrorCode::Refused, why)
}
