//! The clipboard of an X11 desktop: the selection `CLIPBOARD`.
//!
//! X keeps no copy of it. The app that owns the selection answers each paste
//! itself, so putting a text there means to own it and to answer (`serves`),
//! and the app that had it before drops what it held. So what the person had
//! there is read first, in each form their app offers (`asks`), and offhand
//! owns and answers that afterwards, for as long as it runs. When it ends, the
//! desktop's clipboard manager is asked to take it over, as a toolkit asks for
//! an app that ends. Where none runs, what the person had there would be lost
//! with offhand, so then nothing of it is touched.

use std::time::Duration;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{Clipboard, Held};
use x11rb::protocol::xproto::Atom;

pub(crate) mod asks;
pub(crate) mod serves;

use asks::Asker;
use serves::Server;

x11rb::atom_manager! {
    /// The names a selection is asked and answered by.
    pub(crate) Atoms: AtomsCookie {
        CLIPBOARD,
        CLIPBOARD_MANAGER,
        TARGETS,
        MULTIPLE,
        TIMESTAMP,
        SAVE_TARGETS,
        INCR,
        ATOM_PAIR,
        UTF8_STRING,
        TEXT: b"text/plain;charset=utf-8",
        SECRET: b"x-kde-passwordManagerHint",
        OFFHAND_CLIPBOARD,
        DELETE,
        INSERT_PROPERTY,
        INSERT_SELECTION,
    }
}

/// The most bytes of what the person has there that are kept, in all its
/// forms together.
const KEPT_MOST: usize = 64 * 1024 * 1024;

/// One form of what a selection holds: its name, the type and the size of a
/// unit in bits that it is written with, and the bytes.
#[derive(Debug, Clone)]
pub(crate) struct Form {
    pub(crate) target: Atom,
    pub(crate) kind: Atom,
    pub(crate) unit: u8,
    pub(crate) bytes: Vec<u8>,
}

/// The clipboard, as one platform uses it.
pub(crate) struct LinuxClipboard {
    /// The longest one wait for the server, or for the app that owns it.
    request: Duration,
    /// What `keep` took aside.
    kept: Option<Vec<Form>>,
    /// The stamp of what was there when `give_back` last failed. While it
    /// stays, `kept` is still what the person had, and a newer one says that
    /// somebody copied since.
    owed: Option<u64>,
    /// What offhand answers pastes with, while it owns the selection.
    server: Option<Server>,
}

impl LinuxClipboard {
    pub(crate) const fn new(request: Duration) -> Self {
        Self {
            request,
            kept: None,
            owed: None,
            server: None,
        }
    }

    /// What tells one copy from the next. None when the server does not say.
    fn stamp(&self) -> Option<u64> {
        let held = Asker::open(self.request).and_then(|asker| asker.held());
        held.ok().map(|held| held.stamp)
    }

    /// Owns the selection with `forms`. With none, nobody owns it.
    /// `persons` says that they are what the person had there.
    fn own(&mut self, forms: Vec<Form>, persons: bool) -> Result<(), Error> {
        let before = self.server.take();
        if forms.is_empty() {
            Asker::open(self.request)?.disown()?;
        } else {
            self.server = Some(Server::start(forms, persons, self.request)?);
        }
        // The new owner is there before the old one goes.
        drop(before);
        Ok(())
    }
}

impl Clipboard for LinuxClipboard {
    fn held(&mut self) -> Result<Held, Error> {
        Asker::open(self.request)?.held()
    }

    fn text(&mut self, most: usize) -> Result<String, Error> {
        let text = Asker::open(self.request)?.text()?;
        Ok(text.chars().take(most).collect())
    }

    fn keep(&mut self) -> Result<(), Error> {
        let owed = self.owed.take();
        if self.kept.is_some() && owed.is_some() && owed == self.stamp() {
            return Ok(());
        }
        let mut asker = Asker::open(self.request)?;
        if asker.owned()? && !asker.managed()? {
            return Err(Error::new(
                ErrorCode::Refused,
                "no clipboard manager runs on this desktop, so what the person copied would be \
                 lost once offhand ends, and it was left alone; clear the clipboard or start a \
                 clipboard manager",
            ));
        }
        self.kept = Some(asker.forms(KEPT_MOST)?);
        Ok(())
    }

    fn put(&mut self, text: &str) -> Result<(), Error> {
        let forms = if text.is_empty() {
            Vec::new()
        } else {
            Asker::open(self.request)?.forms_of(text)
        };
        self.own(forms, false)
    }

    /// What was kept is forgotten only once it is there again. When the server
    /// did not answer just now, it is given back when the platform ends.
    fn give_back(&mut self, leave: bool) -> Result<(), Error> {
        if let Some(forms) = self.kept.clone().filter(|_| !leave) {
            if let Err(error) = self.own(forms, true) {
                self.owed = self.stamp();
                return Err(error);
            }
        }
        (self.kept, self.owed) = (None, None);
        Ok(())
    }
}

impl Drop for LinuxClipboard {
    /// However the platform ends, a panic included: first what is still kept
    /// is given back, then `server` hands it on.
    fn drop(&mut self) {
        let newer = self.owed.is_some() && self.stamp().is_some_and(|now| Some(now) != self.owed);
        _ = self.give_back(newer);
    }
}
