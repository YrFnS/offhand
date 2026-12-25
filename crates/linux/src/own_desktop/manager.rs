//! The window manager of a desktop of offhand's own. A bare X server shows a
//! window and does nothing else for it: nothing gives one the keyboard,
//! lists them, or keeps one full or folded, and apps wait for a window
//! manager that says what it did. So the thread that keeps the desktop is
//! that window manager: a small one, with no frames, no keys and no mouse
//! of its own, that does what EWMH and ICCCM ask and the rest of this crate
//! reads.
//!
//! - A new window goes where its app asks, or a step beside the last one; a
//!   dialog goes over the middle of the window it is of. It is held to the
//!   screen, comes to the front and gets the keyboard.
//! - A window that is brought to the front takes its dialogs with it, above
//!   it, and the keyboard goes to the one that was asked for.
//! - Minimize unmaps a window, and bringing it to the front maps it again.
//! - Each window keeps a picture of its own (the Composite extension), so
//!   one behind another can be pictured, as under any window manager that
//!   composites.

use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use offhand_core::error::Error;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::composite::{ConnectionExt as _, Redirect};
use x11rb::protocol::xproto::{
    AtomEnum, ChangeWindowAttributesAux, ClientMessageEvent, ConfigureWindowAux,
    ConnectionExt as _, CreateWindowAux, EventMask, InputFocus, PropMode, StackMode, Window as Id,
    WindowClass,
};
use x11rb::wrapper::ConnectionExt as _;

use super::managed::{self, Client, Fold, Places};
use super::server::Server;
use crate::window_list;
use crate::x11::{Desktop, lost};

x11rb::atom_manager! {
    pub(super) Atoms: AtomsCookie {
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST,
        _NET_CLIENT_LIST_STACKING,
        _NET_CLOSE_WINDOW,
        _NET_CURRENT_DESKTOP,
        _NET_FRAME_EXTENTS,
        _NET_MOVERESIZE_WINDOW,
        _NET_NUMBER_OF_DESKTOPS,
        _NET_REQUEST_FRAME_EXTENTS,
        _NET_SUPPORTED,
        _NET_SUPPORTING_WM_CHECK,
        _NET_WM_DESKTOP,
        _NET_WM_NAME,
        _NET_WM_STATE,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WM_STATE_HIDDEN,
        _NET_WM_STATE_MAXIMIZED_HORZ,
        _NET_WM_STATE_MAXIMIZED_VERT,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_DESKTOP,
        _NET_WM_WINDOW_TYPE_DOCK,
        _NET_WM_WINDOW_TYPE_NOTIFICATION,
        _NET_WM_WINDOW_TYPE_SPLASH,
        _NET_WORKAREA,
        UTF8_STRING,
        WM_CHANGE_STATE,
        WM_DELETE_WINDOW,
        WM_PROTOCOLS,
        WM_STATE,
        WM_TAKE_FOCUS,
    }
}

/// How long the thread sleeps between two looks for what the server has to
/// say.
const EVERY: Duration = Duration::from_millis(10);
/// How much of a list of atoms or numbers is read.
const LONGS: u32 = 64;
/// The one workspace.
const WORKSPACE: u32 = 0;

/// The window manager of one X server.
pub(crate) struct Manager {
    pub(super) desktop: Desktop,
    pub(super) atoms: Atoms,
    /// The screen, in pixels.
    pub(super) screen: (u32, u32),
    /// Every window it manages, by the order they came in.
    clients: BTreeMap<u32, Client>,
    /// The same from the back to the front.
    stack: Vec<Id>,
    active: Option<Id>,
    came: u32,
}

impl Manager {
    /// Takes the server of `desktop`, which has no window manager yet.
    pub(crate) fn new(desktop: Desktop, screen: (u32, u32)) -> Result<Self, Error> {
        let conn = desktop.conn();
        let atoms = Atoms::new(conn).map_err(lost)?.reply().map_err(lost)?;
        let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        let listens = ChangeWindowAttributesAux::new().event_mask(mask);
        let root = desktop.root;
        let taken = conn.change_window_attributes(root, &listens);
        taken.map_err(lost)?.check().map_err(lost)?;
        // A server without the extension answers with an error, and a
        // window behind another then has no picture.
        _ = conn
            .composite_query_version(0, 4)
            .map(|asked| asked.reply());
        _ = conn.composite_redirect_subwindows(root, Redirect::AUTOMATIC);
        let check = conn.generate_id().map_err(lost)?;
        let hidden = CreateWindowAux::new().override_redirect(1);
        let class = WindowClass::INPUT_ONLY;
        conn.create_window(0, check, root, -9, -9, 1, 1, 0, class, 0, &hidden)
            .map_err(lost)?;
        let manager = Self {
            desktop,
            atoms,
            screen,
            clients: BTreeMap::new(),
            stack: Vec::new(),
            active: None,
            came: 0,
        };
        let (atom, window, number) = (AtomEnum::ATOM, AtomEnum::WINDOW, AtomEnum::CARDINAL);
        for named in [root, check] {
            let property = atoms._NET_SUPPORTING_WM_CHECK;
            manager.write(named, property, window.into(), &[check])?;
        }
        let (name, text) = (atoms._NET_WM_NAME, atoms.UTF8_STRING);
        manager
            .conn()
            .change_property8(PropMode::REPLACE, check, name, text, b"offhand")
            .map_err(lost)?;
        let supported = [
            atoms._NET_ACTIVE_WINDOW,
            atoms._NET_CLIENT_LIST,
            atoms._NET_CLIENT_LIST_STACKING,
            atoms._NET_CLOSE_WINDOW,
            atoms._NET_MOVERESIZE_WINDOW,
            atoms._NET_REQUEST_FRAME_EXTENTS,
            atoms._NET_WM_STATE,
            atoms._NET_WM_STATE_FULLSCREEN,
            atoms._NET_WM_STATE_HIDDEN,
            atoms._NET_WM_STATE_MAXIMIZED_HORZ,
            atoms._NET_WM_STATE_MAXIMIZED_VERT,
        ];
        manager.write(root, atoms._NET_SUPPORTED, atom.into(), &supported)?;
        manager.write(root, atoms._NET_NUMBER_OF_DESKTOPS, number.into(), &[1])?;
        manager.write(
            root,
            atoms._NET_CURRENT_DESKTOP,
            number.into(),
            &[WORKSPACE],
        )?;
        let area = [0, 0, screen.0, screen.1];
        manager.write(root, atoms._NET_WORKAREA, number.into(), &area)?;
        manager.tell()?;
        // The desktop is ready once the server has taken all of it.
        manager.conn().sync().map_err(lost)?;
        Ok(manager)
    }

    /// Manages the windows until `stop` says so, or the server has ended.
    pub(crate) fn runs(mut self, stop: &Receiver<()>, server: &mut Server) {
        while stop.recv_timeout(EVERY) == Err(RecvTimeoutError::Timeout) {
            if self.turn().is_err() && server.ended() {
                return;
            }
        }
    }

    /// Does what the server has asked for since the last turn. An error of
    /// one window is no reason to stop: it has closed meanwhile.
    fn turn(&mut self) -> Result<(), Error> {
        // Events come in with an answer, so one is asked for (see `Local`).
        self.conn().sync().map_err(lost)?;
        while let Some(event) = self.conn().poll_for_event().map_err(lost)? {
            self.on(event)?;
        }
        self.conn().flush().map_err(lost)
    }

    pub(super) fn conn(&self) -> &impl Connection {
        self.desktop.conn()
    }

    // Every kind of event the protocol has is another crate's list.
    #[expect(clippy::wildcard_enum_match_arm)]
    fn on(&mut self, event: Event) -> Result<(), Error> {
        match event {
            Event::MapRequest(asked) => self.manage(asked.window),
            Event::ConfigureRequest(asked) => self.configure(&asked),
            // Of a window it unmapped itself, the state says that it is
            // folded.
            Event::UnmapNotify(gone) if self.shown(gone.window) => self.forget(gone.window),
            Event::DestroyNotify(gone) => self.forget(gone.window),
            Event::ClientMessage(message) => self.asked(&message),
            _ => Ok(()),
        }
    }

    fn shown(&self, id: Id) -> bool {
        let client = self.client(id);
        client.is_some_and(|client| client.fold != Fold::Minimized)
    }

    pub(super) fn client(&self, id: Id) -> Option<&Client> {
        self.clients.values().find(|client| client.id == id)
    }

    pub(super) fn client_mut(&mut self, id: Id) -> Option<&mut Client> {
        self.clients.values_mut().find(|client| client.id == id)
    }

    /// Puts a window that its app shows on the screen.
    fn manage(&mut self, id: Id) -> Result<(), Error> {
        if self.client(id).is_some() {
            return self.front(id);
        }
        let Some((shown, _)) = window_list::read(&self.desktop, id)? else {
            return Ok(());
        };
        let of = window_list::dialog_of(&self.desktop, id)?;
        let hints = self.numbers(id, AtomEnum::WM_NORMAL_HINTS.into())?;
        let places = Places {
            screen: self.screen,
            of: of.and_then(|of| self.client(of)).map(|of| of.place),
            asked: managed::asks_for_a_place(&hints),
            beside: self.came,
        };
        let place = places.of(shown.bounds);
        let states = self.numbers(id, self.atoms._NET_WM_STATE)?;
        self.came += 1;
        self.clients.insert(
            self.came,
            Client {
                id,
                place,
                fold: Fold::None,
                of,
            },
        );
        self.stack.push(id);
        self.put(id, place)?;
        let atoms = self.atoms;
        let cardinal = AtomEnum::CARDINAL.into();
        self.write(id, atoms._NET_FRAME_EXTENTS, cardinal, &[0; 4])?;
        self.write(id, atoms._NET_WM_DESKTOP, cardinal, &[WORKSPACE])?;
        self.folded(id)?;
        self.conn().map_window(id).map_err(lost)?;
        for (atom, fold) in [
            (atoms._NET_WM_STATE_FULLSCREEN, Fold::Full),
            (atoms._NET_WM_STATE_MAXIMIZED_VERT, Fold::Maximized),
        ] {
            if states.contains(&atom) {
                self.fold(id, fold)?;
                break;
            }
        }
        if self.waits_for_keys(id)? {
            self.front(id)
        } else {
            self.tell()
        }
    }

    /// Whether a window that opens is one the keyboard goes to: a splash
    /// screen, a panel and a message that comes and goes are not.
    fn waits_for_keys(&self, id: Id) -> Result<bool, Error> {
        let atoms = self.atoms;
        let kinds = self.numbers(id, atoms._NET_WM_WINDOW_TYPE)?;
        let none = [
            atoms._NET_WM_WINDOW_TYPE_DESKTOP,
            atoms._NET_WM_WINDOW_TYPE_DOCK,
            atoms._NET_WM_WINDOW_TYPE_NOTIFICATION,
            atoms._NET_WM_WINDOW_TYPE_SPLASH,
        ];
        Ok(!kinds.iter().any(|kind| none.contains(kind)))
    }

    /// Forgets a window that has closed or that its app hid, and hands the
    /// keyboard on to the one in front now.
    fn forget(&mut self, id: Id) -> Result<(), Error> {
        if self.client(id).is_none() {
            return Ok(());
        }
        self.clients.retain(|_, client| client.id != id);
        self.stack.retain(|&other| other != id);
        // Both fail for a window that is gone, which changes nothing.
        let conn = self.conn();
        _ = conn.delete_property(id, self.atoms.WM_STATE);
        _ = conn.delete_property(id, self.atoms._NET_WM_STATE);
        self.hands_on(id)
    }

    /// Gives the keyboard to the front-most window that shows, where `id`,
    /// which shows no more, had it.
    pub(super) fn hands_on(&mut self, id: Id) -> Result<(), Error> {
        if self.active != Some(id) {
            return self.tell();
        }
        self.active = None;
        let next = self.stack.iter().rev().copied().find(|&id| self.shown(id));
        match next {
            Some(next) => self.front(next),
            None => {
                let none = InputFocus::POINTER_ROOT;
                self.conn()
                    .set_input_focus(none, x11rb::NONE, x11rb::CURRENT_TIME)
                    .map_err(lost)?;
                self.tell()
            }
        }
    }

    /// Brings `id` to the front, its dialogs above it, and gives it the
    /// keyboard. A minimized one is shown again.
    pub(super) fn front(&mut self, id: Id) -> Result<(), Error> {
        let Some(client) = self.client_mut(id) else {
            return Ok(());
        };
        if client.fold == Fold::Minimized {
            client.fold = Fold::None;
            self.folded(id)?;
            self.conn().map_window(id).map_err(lost)?;
        }
        let above = |id| self.client(id).and_then(|client| client.of);
        self.stack = managed::raised(&self.stack, id, above);
        for &window in &self.stack {
            let above = ConfigureWindowAux::new().stack_mode(StackMode::ABOVE);
            self.conn().configure_window(window, &above).map_err(lost)?;
        }
        self.active = Some(id);
        self.conn()
            .set_input_focus(InputFocus::POINTER_ROOT, id, x11rb::CURRENT_TIME)
            .map_err(lost)?;
        if self.takes(id, self.atoms.WM_TAKE_FOCUS)? {
            self.send(id, self.atoms.WM_TAKE_FOCUS)?;
        }
        self.tell()
    }

    pub(super) fn takes(&self, id: Id, protocol: u32) -> Result<bool, Error> {
        let takes = self.numbers(id, self.atoms.WM_PROTOCOLS)?;
        Ok(takes.contains(&protocol))
    }

    /// Sends `id` a message of `WM_PROTOCOLS`.
    pub(super) fn send(&self, id: Id, protocol: u32) -> Result<(), Error> {
        let data = [protocol, x11rb::CURRENT_TIME, 0, 0, 0];
        let event = ClientMessageEvent::new(32, id, self.atoms.WM_PROTOCOLS, data);
        let sent = self
            .conn()
            .send_event(false, id, EventMask::NO_EVENT, event);
        sent.map(drop).map_err(lost)
    }

    /// Writes the lists of windows and the active one on the root window.
    fn tell(&self) -> Result<(), Error> {
        let (atoms, root) = (self.atoms, self.desktop.root);
        let window = AtomEnum::WINDOW.into();
        let came: Vec<Id> = self.clients.values().map(|client| client.id).collect();
        self.write(root, atoms._NET_CLIENT_LIST, window, &came)?;
        self.write(root, atoms._NET_CLIENT_LIST_STACKING, window, &self.stack)?;
        let active = [self.active.unwrap_or(x11rb::NONE)];
        self.write(root, atoms._NET_ACTIVE_WINDOW, window, &active)
    }

    pub(super) fn write(
        &self,
        id: Id,
        property: u32,
        kind: u32,
        values: &[u32],
    ) -> Result<(), Error> {
        let conn = self.conn();
        let written = conn.change_property32(PropMode::REPLACE, id, property, kind, values);
        written.map(drop).map_err(lost)
    }

    fn numbers(&self, id: Id, property: u32) -> Result<Vec<u32>, Error> {
        let read = self.desktop.property(id, property, LONGS)?;
        let numbers = read.as_ref().and_then(|read| read.value32());
        Ok(numbers.map(Iterator::collect).unwrap_or_default())
    }
}
