//! A stand-in for a window manager, for the tests of `window` lines on a
//! display that has none: it puts one window of the test's own in a frame,
//! takes the messages of EWMH and ICCCM for it, and does with them what
//! window managers were seen to do, the odd ways of openbox included. What
//! it wrote on the root window it takes back at its end.

use std::sync::mpsc::{Sender, TryRecvError, channel};
use std::thread::{JoinHandle, sleep, spawn};
use std::time::Duration;

use x11rb::connection::Connection;
use x11rb::cookie::VoidCookie;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ChangeWindowAttributesAux, ClientMessageEvent, ConfigureWindowAux,
    ConnectionExt as _, CreateWindowAux, EventMask, PropMode, Window as Id, WindowClass,
};
use x11rb::wrapper::ConnectionExt as _;

use crate::capture_tests::done;
use crate::platform_tests::PATIENCE;
use crate::window_gravity::Framed;
use crate::window_request::Atoms;
use crate::x11::Desktop;

/// What the stand-in does in a way of its own.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Ways {
    /// The gravity of the window, as its hints name it.
    pub(crate) gravity: u32,
    /// It says nothing of the frame it puts around the window.
    pub(crate) silent: bool,
    /// It counts the middle of a frame otherwise than ICCCM does.
    pub(crate) off_middle: bool,
    /// It lists `_NET_WM_STATE_HIDDEN` and writes it on a rolled-up window.
    pub(crate) hides_rolled: bool,
}

/// How the window starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Start {
    Shown,
    /// On the second workspace, while the person is on the first.
    Elsewhere,
    RolledUp,
}

/// The frame: 4 on the left, 6 on the right, 20 above and 8 below.
const FRAME: [u32; 4] = [4, 6, 20, 8];
const SIZE: (u32, u32) = (300, 200);
const SCREEN: (u32, u32) = (800, 600);

/// The stand-in, which ends when this is dropped.
pub(crate) struct StandInManager {
    stop: Option<Sender<()>>,
    works: Option<JoinHandle<()>>,
}

impl Drop for StandInManager {
    fn drop(&mut self) {
        self.stop = None;
        let ended = self.works.take().map(JoinHandle::join);
        assert!(ended.is_none_or(|ended| ended.is_ok()) || std::thread::panicking());
    }
}

impl StandInManager {
    /// Manages `window`, its own corner at (100, 100).
    pub(crate) fn start(window: Id, ways: Ways, start: Start) -> Self {
        let (stop, stopped) = channel::<()>();
        let (ready, managed) = channel::<()>();
        let works = spawn(move || {
            let mut desk = Desk::open(window, ways, start);
            ready.send(()).expect("the test waits");
            while stopped.try_recv() != Err(TryRecvError::Disconnected) {
                desk.turn();
                sleep(Duration::from_millis(2));
            }
            desk.leave();
        });
        managed.recv().expect("the stand-in starts");
        Self {
            stop: Some(stop),
            works: Some(works),
        }
    }
}

struct Desk {
    own: Desktop,
    atoms: Atoms,
    ways: Ways,
    window: Id,
    frame: Id,
    check: Id,
    /// The place as the last request had it, kept as one in the window's
    /// own gravity whatever gravity that request named.
    kept: (i32, i32),
    size: (u32, u32),
}

impl Desk {
    fn open(window: Id, ways: Ways, start: Start) -> Self {
        let own = Desktop::open(PATIENCE).expect("a connection of the stand-in's own");
        let conn = own.conn();
        let atoms = Atoms::new(conn).expect("atoms").reply().expect("atoms");
        let ids = [0; 2].map(|_| conn.generate_id().expect("an id"));
        let look = CreateWindowAux::new().override_redirect(1);
        let class = WindowClass::INPUT_OUTPUT;
        for id in ids {
            done(conn.create_window(0, id, own.root, 0, 0, 9, 9, 0, class, 0, &look));
        }
        let [frame, check] = ids;
        let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        let listens = ChangeWindowAttributesAux::new().event_mask(mask);
        done(conn.change_window_attributes(own.root, &listens));
        done(conn.reparent_window(window, frame, 4, 20));
        let mut desk = Self {
            own,
            atoms,
            ways,
            window,
            frame,
            check,
            kept: (0, 0),
            size: SIZE,
        };
        let (away_x, away_y) = desk.away(ways.gravity.max(1));
        desk.kept = (100 + away_x, 100 + away_y);
        desk.show(ways.gravity.max(1));
        desk.tell(start);
        desk
    }

    /// Writes what the stand-in says of itself and of the window.
    fn tell(&self, start: Start) {
        let (root, atoms, kind) = (self.own.root, &self.atoms, AtomEnum::ATOM);
        let mut takes = vec![
            atoms._NET_MOVERESIZE_WINDOW,
            atoms._NET_WM_STATE,
            atoms._NET_WM_STATE_MAXIMIZED_VERT,
            atoms._NET_WM_STATE_MAXIMIZED_HORZ,
            atoms._NET_WM_STATE_HIDDEN,
            atoms._NET_WM_STATE_SHADED,
        ];
        takes.sort_unstable();
        self.set(root, atoms._NET_SUPPORTED, kind, &takes);
        for id in [root, self.check] {
            let named = atoms._NET_SUPPORTING_WM_CHECK;
            self.set(id, named, AtomEnum::WINDOW, &[self.check]);
        }
        let list = self.own.atoms._NET_CLIENT_LIST;
        self.set(root, list, AtomEnum::WINDOW, &[self.window]);
        self.set(root, atoms._NET_CURRENT_DESKTOP, AtomEnum::CARDINAL, &[0]);
        let on = u32::from(start == Start::Elsewhere);
        self.set(
            self.window,
            atoms._NET_WM_DESKTOP,
            AtomEnum::CARDINAL,
            &[on],
        );
        if !self.ways.silent {
            let extents = atoms._NET_FRAME_EXTENTS;
            self.set(self.window, extents, AtomEnum::CARDINAL, &FRAME);
        }
        let conn = self.own.conn();
        if start != Start::RolledUp {
            done(conn.map_window(self.window));
        }
        if start != Start::Elsewhere {
            done(conn.map_window(self.frame));
        }
        let mut state = Vec::new();
        if start == Start::RolledUp {
            state.push(atoms._NET_WM_STATE_SHADED);
            state.extend(self.ways.hides_rolled.then_some(atoms._NET_WM_STATE_HIDDEN));
        }
        self.state(start == Start::Shown, &state);
    }

    fn set(&self, id: Id, property: Atom, kind: AtomEnum, values: &[u32]) {
        let conn = self.own.conn();
        done(conn.change_property32(PropMode::REPLACE, id, property, kind, values));
    }

    /// `WM_STATE`, which is `IconicState` for a window that is not mapped,
    /// and `_NET_WM_STATE`.
    fn state(&self, shown: bool, ewmh: &[Atom]) {
        let (atoms, kind) = (&self.atoms, AtomEnum::CARDINAL);
        let icccm = if shown { 1 } else { 3 };
        self.set(self.window, atoms.WM_STATE, kind, &[icccm, 0]);
        self.set(self.window, atoms._NET_WM_STATE, AtomEnum::ATOM, ewmh);
    }

    /// How far from the window's own corner the point of `gravity` lies.
    fn away(&self, gravity: u32) -> (i32, i32) {
        let [left, right, top, bottom] = FRAME.map(|side| side.cast_signed());
        let framed = Framed {
            gravity,
            left,
            right,
            top,
            bottom,
        };
        let (x, y) = framed.place((0, 0));
        if !self.ways.off_middle || gravity == 10 {
            return (x, y);
        }
        // As openbox counts it.
        let middle = |at: bool, right: i32, before: i32, after: i32| {
            if at {
                (after - before) / 2 - before
            } else {
                right
            }
        };
        (
            middle((gravity - 1) % 3 == 1, x, left, right),
            middle((gravity - 1) / 3 == 1, y, top, bottom),
        )
    }

    /// Puts the window where `kept` is in `gravity`, in its frame.
    fn show(&self, gravity: u32) {
        let (away_x, away_y) = self.away(gravity);
        let (x, y) = (self.kept.0 - away_x - 4, self.kept.1 - away_y - 20);
        let (width, height) = self.size;
        self.lay((x, y), (width + 10, height + 28), (4, 20), self.size);
    }

    fn lay(&self, at: (i32, i32), frame: (u32, u32), inside: (i32, i32), size: (u32, u32)) {
        let conn = self.own.conn();
        let place = |(x, y): (i32, i32), (width, height): (u32, u32)| {
            let place = ConfigureWindowAux::new().x(x).y(y);
            place.width(width).height(height)
        };
        done(conn.configure_window(self.frame, &place(at, frame)));
        done(conn.configure_window(self.window, &place(inside, size)));
    }

    /// Does what was asked since the last turn.
    fn turn(&mut self) {
        let conn = self.own.conn();
        // The events come with an answer.
        let answer = conn.get_input_focus().expect("a request").reply();
        answer.expect("the server answers");
        let events = std::iter::from_fn(|| conn.poll_for_event().expect("the connection holds"));
        let events: Vec<Event> = events.collect();
        for event in events {
            if let Event::ClientMessage(asked) = event {
                self.asked(&asked);
            }
        }
    }

    fn asked(&mut self, asked: &ClientMessageEvent) {
        let (data, atoms) = (asked.data.as_data32(), self.atoms);
        let own = self.ways.gravity.max(1);
        if asked.type_ == atoms._NET_MOVERESIZE_WINDOW {
            let named = data[0] & 0xff;
            let gravity = if named == 0 { own } else { named };
            let has = |bit: u32| data[0] & (1 << bit) != 0;
            if has(8) {
                let to = (data[1].cast_signed(), data[2].cast_signed());
                // It takes the window to be there already.
                if to == self.kept && !has(10) {
                    return;
                }
                self.kept = to;
            }
            if has(10) {
                self.size = (data[3], data[4]);
            }
            self.show(gravity);
        } else if asked.type_ == atoms._NET_WM_STATE && data[1] == atoms._NET_WM_STATE_SHADED {
            self.state(true, &[]);
            done(self.own.conn().map_window(self.window));
        } else if asked.type_ == atoms._NET_WM_STATE && data[0] == 1 {
            self.lay((0, 0), SCREEN, (0, 0), SCREEN);
            self.state(true, &data[1..3]);
        } else if asked.type_ == atoms._NET_WM_STATE {
            self.show(own);
            self.state(true, &[]);
        } else if asked.type_ == atoms.WM_CHANGE_STATE {
            done(self.own.conn().unmap_window(self.frame));
            self.state(false, &[atoms._NET_WM_STATE_HIDDEN]);
        }
    }

    fn leave(self) {
        let (own, atoms) = (&self.own, &self.atoms);
        for property in [
            own.atoms._NET_CLIENT_LIST,
            atoms._NET_SUPPORTED,
            atoms._NET_SUPPORTING_WM_CHECK,
            atoms._NET_CURRENT_DESKTOP,
        ] {
            let deleted = own.conn().delete_property(own.root, property);
            _ = deleted.map(VoidCookie::check);
        }
    }
}
