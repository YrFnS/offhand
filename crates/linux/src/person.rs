//! The watch on the person's own mouse and keyboard, while a drive batch
//! posts input.
//!
//! A small thread asks the X server for the raw input events (XInput 2.1)
//! of every master device: one for each press of a key, each press of a
//! button (a notch of the wheel is a press of button 4 to 7) and each move
//! of the pointer, whatever device made it. A raw event is no grab and no
//! hook: the window that has the event gets it as it always did. Each
//! event carries the device that made it, which says nothing of what was
//! typed; the thread reads that device and the kind of the event, and
//! keeps neither the key, nor the button, nor the point.
//!
//! **Own input and the person's.** offhand posts through XTEST, and the
//! server gives those events a device of their own, the "XTEST Device"
//! pair (found by that device property, which every server that has XTEST
//! sets, and not by its name). An event counts as offhand's own only when
//! its device is an XTEST one and `input` announced a post of that kind
//! that no event has matched yet (`Tally`). Every other event is input
//! offhand did not post. An event of a physical device is never taken for
//! offhand's own, whatever is pending.
//!
//! What goes unseen or is miscounted:
//!
//! - Another program's XTEST event of a kind that offhand has a post
//!   pending for takes that post's place, and offhand's own event, which
//!   comes next, is the one reported. The count still comes out; only
//!   which event is which is lost. With nothing pending, such an event
//!   counts.
//! - A post that fails takes back its whole announcement, also where part
//!   of it went out (some notches of a wheel): the events that did go out
//!   then count as input of another, and the session pauses. The error of
//!   the failed post stops the line first.
//! - A turn of a smooth-scrolling wheel of a physical device is seen here
//!   by its press of a button only if the server sends one beside the
//!   scroll axes; that was not run (see `PLAN.md`).
//! - A move to the point the pointer is at still makes one event, so it
//!   is announced and matched like any other.
//!
//! `Look` asks the server itself and does not wait for the thread: input
//! just before a batch's last look would otherwise be read by nobody. The
//! thread is there for a watch nobody looks at for a while, through a long
//! `wait`, so that what the server sends does not pile up unread.
//!
//! The watch needs XInput 2.1 or later: raw events carry their device from
//! 2.1. A server with less answers `unsupported` where the watch starts.

use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{InputEvent, PersonInput};
use x11rb::errors::ConnectionError;
use x11rb::protocol::Event;
use x11rb::protocol::xinput::{self, ConnectionExt as _, DeviceId, XIEventMask};
use x11rb::protocol::xproto::ConnectionExt as _;

use crate::watch::EVERY;
use crate::x11::{Desktop, lost};

/// What an input event is to the watch: the kinds `input` posts and the
/// server reports one event for each of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A key going down.
    Key,
    /// A button going down, a notch of the wheel included.
    Button,
    /// The pointer moving.
    Move,
}

impl Kind {
    const fn slot(self) -> usize {
        match self {
            Self::Key => 0,
            Self::Button => 1,
            Self::Move => 2,
        }
    }
}

/// What the server reported of one input event: its kind and whether the
/// device that made it is an XTEST one. Nothing else is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sighting {
    pub(crate) kind: Kind,
    pub(crate) xtest: bool,
}

/// How many events of one kind offhand is about to post.
pub(crate) type Posts = (Kind, u64);

/// The events `input` posts for `event` that the watch is told of: a
/// press, a move or the notches of a wheel. A release is never reported,
/// so none is announced. The key presses of a `Text` depend on the layout,
/// so the platform counts them from the text as laid out (`typing`).
pub(crate) fn counts(event: &InputEvent) -> Option<Posts> {
    match event {
        InputEvent::PointerMove { .. } => Some((Kind::Move, 1)),
        InputEvent::ButtonDown(_) => Some((Kind::Button, 1)),
        InputEvent::Wheel { amount: 0, .. } => None,
        InputEvent::Wheel { amount, .. } => Some((Kind::Button, u64::from(*amount))),
        InputEvent::KeyDown(_) => Some((Kind::Key, 1)),
        InputEvent::ButtonUp(_) | InputEvent::KeyUp(_) | InputEvent::Text(_) => None,
    }
}

/// What the watch has seen and what offhand has announced. It keeps one
/// moment, and a count for each kind of event.
#[derive(Debug)]
pub(crate) struct Tally {
    since: Instant,
    /// Whether a move of the pointer counts.
    moves: bool,
    latest: Option<Instant>,
    /// Posts announced and not yet seen, for each `Kind`.
    pending: [u64; 3],
    /// Why the watch reports nothing more. Set once, and never cleared.
    broken: Option<String>,
}

impl Tally {
    pub(crate) const fn new(since: Instant, moves: bool) -> Self {
        Self {
            since,
            moves,
            latest: None,
            pending: [0; 3],
            broken: None,
        }
    }

    /// Announces `posts`, before they are posted.
    pub(crate) fn expect(&mut self, (kind, many): Posts) {
        let slot = &mut self.pending[kind.slot()];
        *slot = slot.saturating_add(many);
    }

    /// Takes back an announcement whose post failed.
    pub(crate) fn retract(&mut self, (kind, many): Posts) {
        let slot = &mut self.pending[kind.slot()];
        *slot = slot.saturating_sub(many);
    }

    /// Notes an event seen at `at`: it is offhand's own and used up, or it
    /// counts, or, a move with `moves` unset, it does not.
    pub(crate) fn see(&mut self, seen: Sighting, at: Instant) {
        let slot = &mut self.pending[seen.kind.slot()];
        if seen.xtest && *slot > 0 {
            *slot -= 1;
            return;
        }
        if seen.kind == Kind::Move && !self.moves {
            return;
        }
        self.latest = Some(self.latest.map_or(at, |latest| latest.max(at)));
    }

    /// Notes what one look showed, at the moment it is told, or breaks the
    /// watch where the look failed: one nobody answered may have been the
    /// one that showed the person. Returns whether the watch still runs.
    pub(crate) fn note(&mut self, looked: Result<Vec<Sighting>, Error>) -> bool {
        match looked {
            Ok(seen) => {
                let now = Instant::now();
                for one in seen {
                    self.see(one, now);
                }
            }
            Err(error) => self.end(format!(
                "the watch on the person's input could not look ({})",
                error.message
            )),
        }
        self.broken.is_none()
    }

    /// Forgets everything seen so far: what is seen from now on is all.
    pub(crate) fn forget(&mut self, now: Instant) {
        self.since = now;
        self.latest = None;
    }

    /// Breaks the watch for good, because of `why`. The first reason
    /// stays.
    pub(crate) fn end(&mut self, why: String) {
        self.broken.get_or_insert(why);
    }

    /// What the watch has seen. `io`, on this call and every later one,
    /// once the watch is broken.
    pub(crate) fn seen(&self) -> Result<PersonInput, Error> {
        if let Some(why) = &self.broken {
            return Err(Error::new(
                ErrorCode::Io,
                format!(
                    "{why}, so offhand can no longer say whether the person used their mouse or \
                     keyboard; only restarting the session continues"
                ),
            ));
        }
        Ok(PersonInput {
            since: self.since,
            latest: self.latest,
        })
    }
}

/// What the thread and its watch share. The thread ends when the last of
/// these outside it is dropped.
pub(crate) type Shared = Arc<Mutex<Tally>>;

/// Starts the thread that calls `look` once after each sleep of `every`
/// and notes what it returns in the tally it makes. It looks with the
/// tally locked, as `Person::seen` does, so neither holds events the other
/// has not noted yet. It ends once the watch is broken or dropped.
pub(crate) fn spawn(
    every: Duration,
    moves: bool,
    mut look: impl FnMut() -> Result<Vec<Sighting>, Error> + Send + 'static,
) -> Result<Shared, Error> {
    let tally = Arc::new(Mutex::new(Tally::new(Instant::now(), moves)));
    let kept = Arc::downgrade(&tally);
    let watch = move || {
        loop {
            thread::sleep(every);
            let Some(tally) = kept.upgrade() else {
                return;
            };
            let mut tally = tally.lock().unwrap_or_else(PoisonError::into_inner);
            if tally.broken.is_some() || !tally.note(look()) {
                return;
            }
        }
    };
    let started = thread::Builder::new()
        .name("offhand person watch".to_owned())
        .spawn(watch);
    match started {
        Ok(_) => Ok(tally),
        Err(error) => Err(Error::new(
            ErrorCode::Io,
            format!("the thread that watches the person's input could not start: {error}"),
        )),
    }
}

/// A running watch on the person's input. Dropping it ends its thread,
/// and with the thread its connection to the server.
pub(crate) struct Person {
    tally: Shared,
    /// The watch's own connection and its XTEST devices, which the thread
    /// looks through too. Taken only with the tally held, so never waited
    /// for: the lock is there because a connection is used by one at a time.
    server: Arc<Mutex<(Desktop, Vec<DeviceId>)>>,
}

impl Person {
    /// Starts a watch, over a connection of its own to the display the
    /// environment names, where no wait for the server is longer than
    /// `request`. `moves` says whether a move of the pointer counts.
    pub(crate) fn start(moves: bool, request: Duration) -> Result<Self, Error> {
        let own = Desktop::open(request)?;
        let xtest = listen(&own)?;
        let server = Arc::new(Mutex::new((own, xtest)));
        let theirs = Arc::clone(&server);
        let tally = spawn(EVERY, moves, move || look(&theirs))?;
        Ok(Self { tally, server })
    }

    /// What the watch has seen, up to now: it looks first.
    pub(crate) fn seen(&self) -> Result<PersonInput, Error> {
        let mut tally = self.tally.lock().unwrap_or_else(PoisonError::into_inner);
        if tally.broken.is_none() {
            tally.note(look(&self.server));
        }
        tally.seen()
    }

    /// Forgets what the watch has seen, after a question the person
    /// answered with their own input: it looks first, so that the answer is
    /// among what is forgotten.
    pub(crate) fn forget(&self) {
        let mut tally = self.tally.lock().unwrap_or_else(PoisonError::into_inner);
        if tally.broken.is_none() {
            tally.note(look(&self.server));
        }
        tally.forget(Instant::now());
    }

    /// Announces `posts`, which `input` is about to post; what it returns
    /// is for `retract`.
    pub(crate) fn posting(&self, posts: Posts) -> Posts {
        let mut tally = self.tally.lock().unwrap_or_else(PoisonError::into_inner);
        tally.expect(posts);
        posts
    }

    /// Takes back what `posting` announced, because the post failed.
    pub(crate) fn retract(&self, posts: Posts) {
        let mut tally = self.tally.lock().unwrap_or_else(PoisonError::into_inner);
        tally.retract(posts);
    }
}

/// The error for a request the server did not take.
fn unasked(error: ConnectionError) -> Error {
    if matches!(error, ConnectionError::UnsupportedExtension) {
        return Error::new(
            ErrorCode::Unsupported,
            "this X server has no XInput extension, so offhand cannot tell the person's mouse \
             and keyboard from its own input",
        );
    }
    lost(error)
}

/// Checks that the server has XInput 2.1 or later, the first version that
/// names the device behind an input event.
pub(crate) fn need_xi2(own: &Desktop) -> Result<(), Error> {
    let version = own.conn().xinput_xi_query_version(2, 1).map_err(unasked)?;
    let version = version.reply().map_err(lost)?;
    if (version.major_version, version.minor_version) < (2, 1) {
        return Err(Error::new(
            ErrorCode::Unsupported,
            format!(
                "this X server has XInput {}.{} and offhand needs 2.1 or later to tell the \
                 person's input from its own",
                version.major_version, version.minor_version
            ),
        ));
    }
    Ok(())
}

/// The devices of the server that are XTEST ones: the ones every program
/// that posts input with XTEST, offhand's own posts included, makes events
/// through.
pub(crate) fn xtest_devices(own: &Desktop) -> Result<Vec<DeviceId>, Error> {
    let conn = own.conn();
    // An atom the server never made names no property on any device.
    let atom = conn.intern_atom(true, b"XTEST Device").map_err(lost)?;
    let atom = atom.reply().map_err(lost)?.atom;
    let devices = conn
        .xinput_xi_query_device(xinput::Device::ALL)
        .map_err(lost)?;
    let mut xtest = Vec::new();
    for device in devices.reply().map_err(lost)?.infos {
        let listed = conn
            .xinput_xi_list_properties(device.deviceid)
            .map_err(lost)?;
        if listed.reply().map_err(lost)?.properties.contains(&atom) {
            xtest.push(device.deviceid);
        }
    }
    Ok(xtest)
}

/// Asks for the raw input events of the master devices on `own`'s root
/// window, and returns the devices that are XTEST ones.
fn listen(own: &Desktop) -> Result<Vec<DeviceId>, Error> {
    need_xi2(own)?;
    let conn = own.conn();
    let wanted =
        XIEventMask::RAW_KEY_PRESS | XIEventMask::RAW_BUTTON_PRESS | XIEventMask::RAW_MOTION;
    let mask = xinput::EventMask {
        deviceid: xinput::Device::ALL_MASTER.into(),
        mask: vec![wanted],
    };
    let selected = conn.xinput_xi_select_events(own.root, &[mask]);
    selected.map_err(unasked)?.check().map_err(|error| {
        Error::new(
            ErrorCode::Io,
            format!("the X server did not take the request for raw input events: {error}"),
        )
    })?;
    xtest_devices(own)
}

/// What the server sent since the last look: one round trip, which lets
/// the connection read what is waiting, then every event it holds.
fn look(server: &Mutex<(Desktop, Vec<DeviceId>)>) -> Result<Vec<Sighting>, Error> {
    let server = server.lock().unwrap_or_else(PoisonError::into_inner);
    let (conn, xtest) = (server.0.conn(), &server.1);
    conn.get_input_focus()
        .map_err(lost)?
        .reply()
        .map_err(lost)?;
    let mut seen = Vec::new();
    while let Some(event) = x11rb::connection::Connection::poll_for_event(conn).map_err(lost)? {
        if let Some(one) = sighting(&event, xtest) {
            seen.push(one);
        }
    }
    Ok(seen)
}

/// The kind of `event`, when it is a raw one of the three kinds, and
/// whether its device is in `xtest`.
fn sighting(event: &Event, xtest: &[DeviceId]) -> Option<Sighting> {
    let (kind, device) = if let Event::XinputRawKeyPress(raw) = event {
        (Kind::Key, raw.sourceid)
    } else if let Event::XinputRawButtonPress(raw) = event {
        (Kind::Button, raw.sourceid)
    } else if let Event::XinputRawMotion(raw) = event {
        (Kind::Move, raw.sourceid)
    } else {
        return None;
    };
    Some(Sighting {
        kind,
        xtest: xtest.contains(&device),
    })
}
