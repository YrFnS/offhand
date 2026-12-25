//! What the window manager of `manager` does for one window that is there:
//! its place, its size, and whether it is full or folded, as its app asks
//! (`ConfigureRequest`) or a message of EWMH or ICCCM does.

use offhand_core::error::Error;
use offhand_core::perception::Bounds;
use x11rb::protocol::xproto::{
    AtomEnum, CONFIGURE_NOTIFY_EVENT, ClientMessageEvent, ConfigWindow, ConfigureNotifyEvent,
    ConfigureRequestEvent, ConfigureWindowAux, ConnectionExt as _, EventMask, StackMode,
    Window as Id,
};

use super::managed::{self, Fold};
use super::manager::Manager;
use crate::x11::lost;

/// ICCCM's `NormalState` and `IconicState`.
const NORMAL: u32 = 1;
const ICONIC: u32 = 3;

impl Manager {
    /// What an app asks for its own window. A window that is not managed yet
    /// gets it as it is.
    pub(super) fn configure(&mut self, asked: &ConfigureRequestEvent) -> Result<(), Error> {
        let id = asked.window;
        let Some(client) = self.client(id).copied() else {
            let as_asked = ConfigureWindowAux::from_configure_request(asked);
            return self
                .conn()
                .configure_window(id, &as_asked)
                .map(drop)
                .map_err(lost);
        };
        let has = |field: ConfigWindow| asked.value_mask.contains(field);
        if has(ConfigWindow::STACK_MODE) && asked.stack_mode == StackMode::ABOVE {
            self.front(id)?;
        }
        let was = client.place;
        let place = Bounds {
            x: if has(ConfigWindow::X) {
                asked.x.into()
            } else {
                was.x
            },
            y: if has(ConfigWindow::Y) {
                asked.y.into()
            } else {
                was.y
            },
            width: if has(ConfigWindow::WIDTH) {
                asked.width.into()
            } else {
                was.width
            },
            height: if has(ConfigWindow::HEIGHT) {
                asked.height.into()
            } else {
                was.height
            },
        };
        self.place(id, place)
    }

    /// Gives `id` the place `place`, now, or once it is full no more.
    fn place(&mut self, id: Id, place: Bounds) -> Result<(), Error> {
        let Some(client) = self.client_mut(id) else {
            return Ok(());
        };
        let full = matches!(client.fold, Fold::Maximized | Fold::Full);
        client.place = place;
        let shown = if full { self.whole() } else { place };
        self.put(id, shown)
    }

    const fn whole(&self) -> Bounds {
        Bounds {
            x: 0,
            y: 0,
            width: self.screen.0,
            height: self.screen.1,
        }
    }

    /// Places `id`, and tells it: the server says nothing of a place that
    /// was the window's already, and its app may wait to be told.
    pub(super) fn put(&self, id: Id, at: Bounds) -> Result<(), Error> {
        let to = ConfigureWindowAux::new()
            .x(at.x)
            .y(at.y)
            .width(at.width)
            .height(at.height)
            .border_width(0);
        self.conn().configure_window(id, &to).map_err(lost)?;
        let short = |number: i32| i16::try_from(number).unwrap_or_default();
        let told = ConfigureNotifyEvent {
            response_type: CONFIGURE_NOTIFY_EVENT,
            sequence: 0,
            event: id,
            window: id,
            above_sibling: x11rb::NONE,
            x: short(at.x),
            y: short(at.y),
            width: u16::try_from(at.width).unwrap_or(u16::MAX),
            height: u16::try_from(at.height).unwrap_or(u16::MAX),
            border_width: 0,
            override_redirect: false,
        };
        let sent = self
            .conn()
            .send_event(false, id, EventMask::STRUCTURE_NOTIFY, told);
        sent.map(drop).map_err(lost)
    }

    /// A message of EWMH or ICCCM to the root window.
    pub(super) fn asked(&mut self, message: &ClientMessageEvent) -> Result<(), Error> {
        let (atoms, id) = (self.atoms, message.window);
        let data = message.data.as_data32();
        let kind = message.type_;
        if kind == atoms._NET_REQUEST_FRAME_EXTENTS {
            let cardinal = AtomEnum::CARDINAL.into();
            return self.write(id, atoms._NET_FRAME_EXTENTS, cardinal, &[0; 4]);
        }
        let Some(client) = self.client(id).copied() else {
            return Ok(());
        };
        if kind == atoms._NET_ACTIVE_WINDOW {
            self.front(id)
        } else if kind == atoms._NET_CLOSE_WINDOW {
            if self.takes(id, atoms.WM_DELETE_WINDOW)? {
                return self.send(id, atoms.WM_DELETE_WINDOW);
            }
            Ok(())
        } else if kind == atoms.WM_CHANGE_STATE && data[0] == ICONIC {
            self.fold(id, Fold::Minimized)?;
            self.conn().unmap_window(id).map_err(lost)?;
            self.hands_on(id)
        } else if kind == atoms._NET_MOVERESIZE_WINDOW {
            self.place(id, managed::moved(client.place, data))
        } else if kind == atoms._NET_WM_STATE {
            let atom = |fold: Fold| match fold {
                Fold::Full => atoms._NET_WM_STATE_FULLSCREEN,
                Fold::Maximized => atoms._NET_WM_STATE_MAXIMIZED_VERT,
                Fold::Minimized | Fold::None => x11rb::NONE,
            };
            let named = [Fold::Full, Fold::Maximized].into_iter();
            let mut named = named.filter(|fold| data[1..3].contains(&atom(*fold)));
            match named.next() {
                Some(fold) => self.fold(id, managed::toggled(client.fold, fold, data[0])),
                None => Ok(()),
            }
        } else {
            Ok(())
        }
    }

    /// Makes `id` full, folded or neither, and says so on it.
    pub(super) fn fold(&mut self, id: Id, fold: Fold) -> Result<(), Error> {
        let whole = self.whole();
        let Some(client) = self.client_mut(id) else {
            return Ok(());
        };
        client.fold = fold;
        let place = client.place;
        self.folded(id)?;
        match fold {
            Fold::Maximized | Fold::Full => self.put(id, whole),
            Fold::None => self.put(id, place),
            Fold::Minimized => Ok(()),
        }
    }

    /// Writes on `id` how it is folded.
    pub(super) fn folded(&self, id: Id) -> Result<(), Error> {
        let atoms = self.atoms;
        let fold = self.client(id).map_or(Fold::None, |client| client.fold);
        let (state, marks) = match fold {
            Fold::None => (NORMAL, vec![]),
            Fold::Minimized => (ICONIC, vec![atoms._NET_WM_STATE_HIDDEN]),
            Fold::Full => (NORMAL, vec![atoms._NET_WM_STATE_FULLSCREEN]),
            Fold::Maximized => (
                NORMAL,
                vec![
                    atoms._NET_WM_STATE_MAXIMIZED_VERT,
                    atoms._NET_WM_STATE_MAXIMIZED_HORZ,
                ],
            ),
        };
        let kind = atoms.WM_STATE;
        self.write(id, atoms.WM_STATE, kind, &[state, x11rb::NONE])?;
        self.write(id, atoms._NET_WM_STATE, AtomEnum::ATOM.into(), &marks)
    }
}
