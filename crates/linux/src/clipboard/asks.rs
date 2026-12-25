//! Asking the app that owns the clipboard for what it holds.

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::Held;
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt as _, CreateWindowAux, EventMask, PropMode, Property, Window,
    WindowClass,
};
use x11rb::wrapper::ConnectionExt as _;

use super::{Atoms, Form};
use crate::x11::{Desktop, lost};

/// The rest between two looks for the owner's answer.
const REST: Duration = Duration::from_millis(2);

/// What a request to write a property takes beside its bytes.
const OVERHEAD: usize = 64;

/// A connection and a window of its own, which is never shown and takes the
/// answers.
pub(crate) struct Asker {
    pub(crate) desktop: Desktop,
    pub(crate) window: Window,
    pub(crate) atoms: Atoms,
    request: Duration,
}

impl Asker {
    pub(crate) fn open(request: Duration) -> Result<Self, Error> {
        let desktop = Desktop::open(request)?;
        let conn = desktop.conn();
        let window = conn.generate_id().map_err(lost)?;
        let events = CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE);
        let class = WindowClass::INPUT_ONLY;
        conn.create_window(0, window, desktop.root, -1, -1, 1, 1, 0, class, 0, &events)
            .map_err(lost)?
            .check()
            .map_err(lost)?;
        let atoms = Atoms::new(conn).map_err(lost)?.reply().map_err(lost)?;
        Ok(Self {
            desktop,
            window,
            atoms,
            request,
        })
    }

    fn owner(&self, selection: Atom) -> Result<Window, Error> {
        let asked = self.desktop.conn().get_selection_owner(selection);
        Ok(asked.map_err(lost)?.reply().map_err(lost)?.owner)
    }

    /// Whether some app has something there.
    pub(crate) fn owned(&self) -> Result<bool, Error> {
        Ok(self.owner(self.atoms.CLIPBOARD)? != x11rb::NONE)
    }

    /// Whether a clipboard manager runs.
    pub(crate) fn managed(&self) -> Result<bool, Error> {
        Ok(self.owner(self.atoms.CLIPBOARD_MANAGER)? != x11rb::NONE)
    }

    /// Leaves nobody the owner.
    pub(crate) fn disown(&self) -> Result<(), Error> {
        // Only a request that is newer than the owner's takes it away.
        let (conn, time) = (self.desktop.conn(), self.time()?);
        let none = conn.set_selection_owner(x11rb::NONE, self.atoms.CLIPBOARD, time);
        none.map_err(lost)?.check().map_err(lost)?;
        Ok(())
    }

    /// The server's time now, which it stamps a changed property with.
    pub(crate) fn time(&self) -> Result<u32, Error> {
        let (conn, property) = (self.desktop.conn(), self.atoms.OFFHAND_CLIPBOARD);
        let kind = AtomEnum::STRING;
        conn.change_property8(PropMode::APPEND, self.window, property, kind, &[])
            .map_err(lost)?;
        let changed = |event| {
            let Event::PropertyNotify(event) = event else {
                return None;
            };
            (event.atom == property).then_some(event.time)
        };
        let time = self.wait(changed)?;
        time.ok_or_else(|| Error::new(ErrorCode::Io, "the X server did not tell the time"))
    }

    /// The first event that `wanted` takes, None when none came in time.
    fn wait<T>(&self, mut wanted: impl FnMut(Event) -> Option<T>) -> Result<Option<T>, Error> {
        let (conn, until) = (self.desktop.conn(), Instant::now() + self.request);
        loop {
            // Events come with the answer to a request (`local`).
            conn.sync().map_err(lost)?;
            while let Some(event) = conn.poll_for_event().map_err(lost)? {
                if let Some(found) = wanted(event) {
                    return Ok(Some(found));
                }
            }
            if Instant::now() >= until {
                return Ok(None);
            }
            sleep(REST);
        }
    }

    /// The selection as `target`. None when its owner has no such form.
    fn form(&self, target: Atom) -> Result<Option<Form>, Error> {
        let (conn, atoms) = (self.desktop.conn(), &self.atoms);
        let property = atoms.OFFHAND_CLIPBOARD;
        let now = x11rb::CURRENT_TIME;
        conn.convert_selection(self.window, atoms.CLIPBOARD, target, property, now)
            .map_err(lost)?;
        let answer = |event| {
            let Event::SelectionNotify(event) = event else {
                return None;
            };
            (event.target == target).then_some(event.property)
        };
        let Some(answer) = self.wait(answer)? else {
            return Err(Error::new(
                ErrorCode::Io,
                format!(
                    "the app that has the clipboard did not answer within {} ms \
                     (limits.request_millis)",
                    self.request.as_millis()
                ),
            ));
        };
        if answer == x11rb::NONE {
            return Ok(None);
        }
        let mut form = self.take(target)?;
        if form.kind != atoms.INCR {
            return Ok(Some(form));
        }
        // It comes in pieces, each written once the one before was deleted,
        // and an empty one last.
        form.bytes.clear();
        loop {
            let written = |event| {
                let Event::PropertyNotify(event) = event else {
                    return None;
                };
                (event.atom == property && event.state == Property::NEW_VALUE).then_some(())
            };
            if self.wait(written)?.is_none() {
                return Err(Error::new(
                    ErrorCode::Io,
                    "the app that has the clipboard stopped in the middle of its answer",
                ));
            }
            let piece = self.take(target)?;
            if piece.bytes.is_empty() {
                return Ok(Some(form));
            }
            (form.kind, form.unit) = (piece.kind, piece.unit);
            form.bytes.extend(piece.bytes);
        }
    }

    /// What the owner wrote for `target`, which is deleted with that.
    fn take(&self, target: Atom) -> Result<Form, Error> {
        let (conn, property) = (self.desktop.conn(), self.atoms.OFFHAND_CLIPBOARD);
        let any = AtomEnum::ANY;
        let read = conn.get_property(true, self.window, property, any, 0, u32::MAX / 4);
        let read = read.map_err(lost)?.reply().map_err(lost)?;
        Ok(Form {
            target,
            kind: read.type_,
            unit: read.format,
            bytes: read.value,
        })
    }

    /// The names of the forms its owner has.
    fn targets(&self) -> Result<Vec<Atom>, Error> {
        let Some(form) = self.form(self.atoms.TARGETS)? else {
            return Ok(Vec::new());
        };
        let (numbers, _) = form.bytes.as_chunks();
        Ok(numbers.iter().copied().map(u32::from_ne_bytes).collect())
    }

    /// The first of the forms of a text that is among `targets`.
    fn text_target(&self, targets: &[Atom]) -> Option<Atom> {
        let texts = [
            self.atoms.UTF8_STRING,
            self.atoms.TEXT,
            AtomEnum::STRING.into(),
        ];
        texts.into_iter().find(|text| targets.contains(text))
    }

    pub(crate) fn held(&self) -> Result<Held, Error> {
        let owner = self.owner(self.atoms.CLIPBOARD)?;
        if owner == x11rb::NONE {
            return Ok(Held {
                stamp: 0,
                text: false,
                secret: false,
            });
        }
        // When it took the selection, by the server's time: an app that copies
        // once more says another.
        let since = self.form(self.atoms.TIMESTAMP)?;
        let since = since.and_then(|form| Some(u32::from_ne_bytes(*form.bytes.first_chunk()?)));
        let targets = self.targets()?;
        let secret = if targets.contains(&self.atoms.SECRET) {
            let hint = self.form(self.atoms.SECRET)?;
            hint.is_none_or(|hint| hint.bytes == b"secret")
        } else {
            false
        };
        Ok(Held {
            stamp: u64::from(owner) << 32 | u64::from(since.unwrap_or_default()),
            text: self.text_target(&targets).is_some(),
            secret,
        })
    }

    pub(crate) fn text(&self) -> Result<String, Error> {
        let target = self.text_target(&self.targets()?);
        let form = target.map(|target| self.form(target)).transpose()?;
        let Some(form) = form.flatten() else {
            return Err(Error::new(
                ErrorCode::Refused,
                "the clipboard holds no text",
            ));
        };
        Ok(if form.kind == u32::from(AtomEnum::STRING) {
            // Latin-1, whose bytes are the first characters of Unicode.
            form.bytes.into_iter().map(char::from).collect()
        } else {
            String::from_utf8_lossy(&form.bytes).into_owned()
        })
    }

    /// Everything its owner has, of `most` bytes at most. `refused` when it is
    /// more, or more than offhand can answer a paste with in one piece.
    pub(crate) fn forms(&mut self, most: usize) -> Result<Vec<Form>, Error> {
        let atoms = &self.atoms;
        // Not forms of it, but questions about it and requests to its owner.
        let others = [
            atoms.TARGETS,
            atoms.MULTIPLE,
            atoms.TIMESTAMP,
            atoms.SAVE_TARGETS,
            atoms.DELETE,
            atoms.INSERT_PROPERTY,
            atoms.INSERT_SELECTION,
        ];
        if !self.owned()? {
            return Ok(Vec::new());
        }
        let one = self.desktop.conn().maximum_request_bytes() - OVERHEAD;
        let (mut forms, mut size) = (Vec::new(), 0);
        for target in self.targets()? {
            // The names of things of its app's own connection.
            let drawn = [AtomEnum::PIXMAP, AtomEnum::BITMAP, AtomEnum::DRAWABLE];
            if others.contains(&target) || drawn.map(u32::from).contains(&target) {
                continue;
            }
            let Some(form) = self.form(target)? else {
                continue;
            };
            size += form.bytes.len();
            if form.bytes.len() > one || size > most {
                return Err(cannot_come_back("it is too large"));
            }
            forms.push(form);
        }
        if forms.is_empty() {
            return Err(cannot_come_back("its app gives no form of it"));
        }
        Ok(forms)
    }

    /// `text` in the forms an app asks for one in.
    pub(crate) fn forms_of(&self, text: &str) -> Vec<Form> {
        let form = |target| Form {
            target,
            kind: target,
            unit: 8,
            bytes: text.as_bytes().to_vec(),
        };
        vec![form(self.atoms.UTF8_STRING), form(self.atoms.TEXT)]
    }
}

fn cannot_come_back(why: &str) -> Error {
    Error::new(
        ErrorCode::Refused,
        format!(
            "what the person has on the clipboard could not be put back afterwards: {why}. It \
             was left alone"
        ),
    )
}
