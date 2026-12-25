//! Owning the clipboard: a thread that answers each app that pastes, until
//! another one takes the selection or the platform ends.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use x11rb::connection::Connection;
use x11rb::errors::ConnectionError;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt as _, EventMask, PropMode, SELECTION_NOTIFY_EVENT,
    SelectionNotifyEvent, SelectionRequestEvent, Window,
};
use x11rb::wrapper::ConnectionExt as _;

use super::Form;
use super::asks::Asker;
use crate::x11::lost;

/// How long one wait for a question lasts, and so how late an end is seen.
const LOOK: Duration = Duration::from_millis(100);

/// How long a clipboard manager has to take over what the person had there.
const HANDS_ON: Duration = Duration::from_secs(1);

/// The thread that owns the selection. It ends with this.
pub(crate) struct Server {
    ends: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.ends.store(true, SeqCst);
        if let Some(thread) = self.thread.take() {
            _ = thread.join();
        }
    }
}

impl Server {
    /// Returns once the thread owns the selection.
    pub(crate) fn start(forms: Vec<Form>, persons: bool, request: Duration) -> Result<Self, Error> {
        let ends = Arc::<AtomicBool>::default();
        let (told, owns) = channel();
        let ended = ends.clone();
        let serve = move || {
            if let Some(owner) = Owner::new(forms, request, &told) {
                owner.serves(&ended, persons);
            }
        };
        let thread = thread::Builder::new()
            .name("offhand clipboard".to_owned())
            .spawn(serve);
        let failed = |error: String| {
            let why = format!("the thread that holds the clipboard could not start: {error}");
            Error::new(ErrorCode::Io, why)
        };
        let thread = thread.map_err(|error| failed(error.to_string()))?;
        owns.recv().map_err(|error| failed(error.to_string()))??;
        Ok(Self {
            ends,
            thread: Some(thread),
        })
    }
}

struct Owner {
    asker: Asker,
    forms: Vec<Form>,
    /// Since when it owns the selection, by the server's time.
    since: u32,
}

impl Owner {
    /// Takes the selection, and tells `told` whether it has it.
    fn new(forms: Vec<Form>, request: Duration, told: &Sender<Result<(), Error>>) -> Option<Self> {
        let taken = Asker::open(request).and_then(|asker| {
            let (since, clipboard) = (asker.time()?, asker.atoms.CLIPBOARD);
            let conn = asker.desktop.conn();
            conn.set_selection_owner(asker.window, clipboard, since)
                .map_err(lost)?;
            let owner = conn.get_selection_owner(clipboard).map_err(lost)?;
            if owner.reply().map_err(lost)?.owner == asker.window {
                Ok((asker, since))
            } else {
                Err(Error::new(
                    ErrorCode::Io,
                    "the X server gave the clipboard to another app",
                ))
            }
        });
        match taken {
            Ok((asker, since)) => {
                told.send(Ok(())).ok()?;
                Some(Self {
                    asker,
                    forms,
                    since,
                })
            }
            Err(error) => {
                _ = told.send(Err(error));
                None
            }
        }
    }

    /// Answers until another app has the selection, or until `ends`, and then
    /// hands what is the person's on first.
    fn serves(self, ends: &AtomicBool, persons: bool) {
        let mut until = None;
        loop {
            match self.answer_next() {
                // Another app took it, or the manager has it all.
                Ok(true) | Err(_) => return,
                Ok(false) => {}
            }
            match until {
                Some(until) if Instant::now() >= until => return,
                Some(_) => {}
                None if ends.load(SeqCst) => {
                    if !persons || self.hand_on().is_err() {
                        return;
                    }
                    until = Some(Instant::now() + HANDS_ON);
                }
                None => {}
            }
        }
    }

    /// Asks the clipboard manager to take over every form.
    fn hand_on(&self) -> Result<(), ConnectionError> {
        let (conn, atoms) = (self.asker.desktop.conn(), &self.asker.atoms);
        let (window, property) = (self.asker.window, atoms.OFFHAND_CLIPBOARD);
        let all: Vec<Atom> = self.forms.iter().map(|form| form.target).collect();
        conn.change_property32(PropMode::REPLACE, window, property, AtomEnum::ATOM, &all)?;
        let (to, what) = (atoms.CLIPBOARD_MANAGER, atoms.SAVE_TARGETS);
        conn.convert_selection(window, to, what, property, x11rb::CURRENT_TIME)?;
        conn.flush()
    }

    /// Waits `LOOK` for the next question and answers it. True once there is
    /// nothing more to answer.
    fn answer_next(&self) -> Result<bool, ConnectionError> {
        let (conn, atoms) = (self.asker.desktop.conn(), &self.asker.atoms);
        let until = Instant::now() + LOOK;
        loop {
            // Events come with the answer to a request (`local`).
            conn.sync().map_err(|_| ConnectionError::UnknownError)?;
            while let Some(event) = conn.poll_for_event()? {
                let taken = matches!(event, Event::SelectionClear(_));
                let told = matches!(&event, Event::SelectionNotify(told)
                    if told.target == atoms.SAVE_TARGETS);
                if taken || told {
                    return Ok(true);
                }
                if let Event::SelectionRequest(asked) = event {
                    self.answer(&asked)?;
                }
            }
            if Instant::now() >= until {
                return Ok(false);
            }
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn answer(&self, asked: &SelectionRequestEvent) -> Result<(), ConnectionError> {
        let conn = self.asker.desktop.conn();
        // An old client names none and means one of the target's name.
        let property = if asked.property == x11rb::NONE {
            asked.target
        } else {
            asked.property
        };
        let written = if asked.target == self.asker.atoms.MULTIPLE {
            self.write_each(asked.requestor, property)?
        } else {
            self.write(asked.requestor, property, asked.target)?
        };
        let told = SelectionNotifyEvent {
            response_type: SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: asked.time,
            requestor: asked.requestor,
            selection: asked.selection,
            target: asked.target,
            property: if written { property } else { x11rb::NONE },
        };
        conn.send_event(false, asked.requestor, EventMask::NO_EVENT, told)?;
        conn.flush()
    }

    /// Writes the form `target` to `property` of `to`. False when there is none.
    fn write(&self, to: Window, property: Atom, target: Atom) -> Result<bool, ConnectionError> {
        let (conn, atoms) = (self.asker.desktop.conn(), &self.asker.atoms);
        let replace = PropMode::REPLACE;
        if target == atoms.TARGETS {
            let mut all = vec![atoms.TARGETS, atoms.MULTIPLE, atoms.TIMESTAMP];
            all.extend(self.forms.iter().map(|form| form.target));
            conn.change_property32(replace, to, property, AtomEnum::ATOM, &all)?;
            return Ok(true);
        }
        if target == atoms.TIMESTAMP {
            conn.change_property32(replace, to, property, AtomEnum::INTEGER, &[self.since])?;
            return Ok(true);
        }
        let Some(form) = self.forms.iter().find(|form| form.target == target) else {
            return Ok(false);
        };
        let units = form.bytes.len() / usize::from(form.unit.max(8) / 8);
        let units = u32::try_from(units).unwrap_or_default();
        let (kind, unit) = (form.kind, form.unit.max(8));
        conn.change_property(replace, to, property, kind, unit, units, &form.bytes)?;
        Ok(true)
    }

    /// Answers several targets in one, as the pairs in `property` of `to` say:
    /// a target and the property it goes to. One there is none for is told by
    /// the name of no property.
    fn write_each(&self, to: Window, property: Atom) -> Result<bool, ConnectionError> {
        let (conn, any) = (self.asker.desktop.conn(), AtomEnum::ANY);
        let read = conn.get_property(false, to, property, any, 0, u32::MAX / 4)?;
        let Ok(read) = read.reply() else {
            return Ok(false);
        };
        let mut pairs: Vec<Atom> = read.value32().into_iter().flatten().collect();
        for pair in pairs.as_chunks_mut::<2>().0 {
            if !self.write(to, pair[1], pair[0])? {
                pair[1] = x11rb::NONE;
            }
        }
        let kind = self.asker.atoms.ATOM_PAIR;
        conn.change_property32(PropMode::REPLACE, to, property, kind, &pairs)?;
        Ok(true)
    }
}
