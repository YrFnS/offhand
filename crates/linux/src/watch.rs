//! The watch on one key of the person's keyboard.
//!
//! A small thread asks the X server every few milliseconds which keys are
//! down, over a connection of its own, and notes the moment of each press
//! of that one key. It only looks: nothing is grabbed, so the key reaches
//! the person's app as it always did. The server answers for the whole
//! keyboard at once; the thread reads the one key's bit of the answer and
//! keeps nothing of the rest.
//!
//! A press that begins and ends between two looks is not seen: X keeps no
//! mark of one. `EVERY` is shorter than a key stays down under a finger,
//! and core holds the key down for at least twice as long when it posts it
//! itself (`safety.stop_pace_millis`).
//!
//! A typed character may be on the watched key too, and core does not
//! count those presses as its own. So the thread looks with the unread
//! presses locked, and typing holds that lock from the press of such a
//! key to its release (`Watch::own`): no look falls between the two, and
//! the watch sees none of them.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use offhand_core::actions::Key;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::InputKey;
use x11rb::protocol::xproto::ConnectionExt as _;

use crate::input::keycode;
use crate::x11::{Desktop, lost};

/// How long the thread sleeps between two looks: short enough that a tap
/// is still down at one of them.
pub(crate) const EVERY: Duration = Duration::from_millis(10);

/// The most unread presses kept, as `Platform::presses` promises. One
/// more breaks the watch: see `Unread`.
pub(crate) const KEPT: usize = 256;

/// The presses nobody has taken yet. It never drops one silently: a press
/// that does not fit, or a look the server did not answer, breaks the
/// watch for good, because the presses that stop a session may be among
/// those it could not hold or did not see.
#[derive(Debug, Default)]
pub(crate) struct Unread {
    /// Oldest first, `KEPT` at most.
    presses: Vec<Instant>,
    /// Why the watch reports nothing more. Set once, and never cleared.
    broken: Option<String>,
}

impl Unread {
    /// Adds a press. False once the watch is broken.
    pub(crate) fn keep(&mut self, press: Instant) -> bool {
        if self.presses.len() >= KEPT {
            self.end(format!(
                "more presses of the watched key went unread than the {KEPT} offhand keeps"
            ));
        }
        if self.broken.is_none() {
            self.presses.push(press);
        }
        self.broken.is_none()
    }

    /// Breaks the watch for good, because of `why`. The first reason
    /// stays.
    pub(crate) fn end(&mut self, why: String) {
        self.broken.get_or_insert(why);
    }

    /// The presses since the last call, oldest first. `io`, on this call
    /// and every later one, once the watch is broken.
    pub(crate) fn take(&mut self) -> Result<Vec<Instant>, Error> {
        if let Some(why) = &self.broken {
            return Err(Error::new(
                ErrorCode::Io,
                format!(
                    "{why}, so offhand can no longer say what the person pressed; only \
                     restarting it continues"
                ),
            ));
        }
        Ok(std::mem::take(&mut self.presses))
    }
}

/// What the thread and its watch share. The thread ends when the last of
/// these outside it is dropped.
pub(crate) type Shared = Arc<Mutex<Unread>>;

/// A running watch on one key. Dropping it ends its thread, and with the
/// thread its connection to the server.
pub(crate) struct Watch {
    key: Key,
    /// The code of the key on the keyboard, as the layout had it when
    /// the watch began.
    code: u8,
    unread: Shared,
}

impl Watch {
    /// Starts a watch on `key`, over a connection of its own to the
    /// display the environment names, where no wait for the server is
    /// longer than `request`. `unsupported` when `key` is one the keyboard
    /// layout has no key for.
    // shortcut: the key is found in the layout once, when the watch
    // starts; a layout the person changes to afterwards that puts the key
    // elsewhere is not followed. Read the layout again on the server's
    // MappingNotify when a real layout moves a named key.
    pub(crate) fn start(key: Key, request: Duration) -> Result<Self, Error> {
        let own = Desktop::open(request)?;
        let code = keycode(&own, InputKey::Key(key))?;
        let unread = spawn(EVERY, move || down(&own, code))?;
        Ok(Self { key, code, unread })
    }

    pub(crate) const fn key(&self) -> Key {
        self.key
    }

    /// The presses since the last call, oldest first; an error for good
    /// once the watch is broken.
    pub(crate) fn take(&self) -> Result<Vec<Instant>, Error> {
        let mut unread = self.unread.lock().unwrap_or_else(PoisonError::into_inner);
        unread.take()
    }

    /// Keeps the watch from looking for as long as what it returns
    /// lives, where `code` is the key it watches: offhand is about to
    /// press that key and let it go, and those are not the person's.
    /// None for any other key.
    pub(crate) fn own(&self, code: u8) -> Option<MutexGuard<'_, Unread>> {
        (code == self.code).then(|| unlooked(&self.unread))
    }
}

/// The unread presses of `shared`, locked: the thread does not look at
/// the keyboard until the lock is let go.
pub(crate) fn unlooked(shared: &Shared) -> MutexGuard<'_, Unread> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether the key with the code `code` is down right now.
fn down(desktop: &Desktop, code: u8) -> Result<bool, Error> {
    let asked = desktop.conn().query_keymap().map_err(lost)?;
    let keys = asked.reply().map_err(lost)?.keys;
    Ok(is_down(&keys, code))
}

/// Whether `keys`, one bit for each key code from 0 up, has `code` down.
pub(crate) const fn is_down(keys: &[u8; 32], code: u8) -> bool {
    keys[(code / 8) as usize] & (1 << (code % 8)) != 0
}

/// Starts the thread that calls `state`, whether the key is down, once at
/// its start and then once after each sleep of `every`.
pub(crate) fn spawn(
    every: Duration,
    mut state: impl FnMut() -> Result<bool, Error> + Send + 'static,
) -> Result<Shared, Error> {
    let unread = Shared::default();
    let kept = Arc::downgrade(&unread);
    let watch = move || {
        // None until the first look, which only says whether the key is
        // down already: a key held since before the watch began is no
        // press.
        let mut was_down = None;
        loop {
            let Some(unread) = kept.upgrade() else {
                return;
            };
            // Locked before the look, so that none falls inside a press
            // offhand makes itself (`Watch::own`).
            let mut unread = unlooked(&unread);
            match state() {
                Ok(down) => {
                    let pressed = down && was_down == Some(false);
                    // A broken watch reports nothing more, so it looks no
                    // more.
                    if pressed && !unread.keep(Instant::now()) {
                        return;
                    }
                    was_down = Some(down);
                }
                Err(error) => {
                    // A look nobody answered may have been the one that
                    // showed a press.
                    unread.end(format!(
                        "the watch on the key could not look ({})",
                        error.message
                    ));
                    return;
                }
            }
            drop(unread);
            thread::sleep(every);
        }
    };
    let started = thread::Builder::new()
        .name("offhand key watch".to_owned())
        .spawn(watch);
    match started {
        Ok(_) => Ok(unread),
        Err(error) => Err(Error::new(
            ErrorCode::Io,
            format!("the thread that watches the key could not start: {error}"),
        )),
    }
}
