//! The watch on one key of the person's keyboard.
//!
//! A small thread asks Windows every few milliseconds whether that one key
//! is down, and notes the moment of each press. It only looks: nothing is
//! hooked, so no keystroke passes through offhand, the key reaches the
//! person's app as it always did, and the state of no other key is ever
//! asked for.
//!
//! Windows answers "not down" while the window in front belongs to a
//! program of a higher integrity level (one run as administrator, when
//! offhand is not), on the secure desktop and on a locked screen. Presses
//! made there are not seen.

use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use offhand_core::actions::{Key, NamedKey};
use offhand_core::error::{Error, ErrorCode};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_BACK, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_F1, VK_HOME, VK_INSERT,
    VK_LEFT, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB, VK_UP,
};

/// How long the thread sleeps between two looks: short enough that a tap
/// is still down at one of them. `look` says what covers a shorter one.
pub(crate) const EVERY: Duration = Duration::from_millis(10);

/// The most unread presses kept, as `Platform::presses` promises. One
/// more breaks the watch: see `Unread`.
pub(crate) const KEPT: usize = 256;

/// The presses nobody has taken yet. It never drops one silently: a press
/// that does not fit breaks the watch for good, because the presses that
/// stop a session may be among those it could no longer hold.
#[derive(Debug, Default)]
pub(crate) struct Unread {
    /// Oldest first, `KEPT` at most.
    presses: Vec<Instant>,
    /// Set by the press that did not fit, and never cleared.
    lost: bool,
}

impl Unread {
    /// Adds a press. False once one did not fit.
    pub(crate) fn keep(&mut self, press: Instant) -> bool {
        if self.presses.len() >= KEPT {
            self.lost = true;
        }
        if !self.lost {
            self.presses.push(press);
        }
        !self.lost
    }

    /// The presses since the last call, oldest first. `io`, on this call
    /// and every later one, once a press did not fit.
    pub(crate) fn take(&mut self) -> Result<Vec<Instant>, Error> {
        if self.lost {
            return Err(Error::new(
                ErrorCode::Io,
                format!(
                    "more presses of the watched key went unread than the {KEPT} offhand keeps,                      so it can no longer say what the person pressed; only restarting offhand                      continues"
                ),
            ));
        }
        Ok(std::mem::take(&mut self.presses))
    }
}

/// What the thread and its watch share. The thread ends when the last of
/// these outside it is dropped.
pub(crate) type Shared = Arc<Mutex<Unread>>;

/// A running watch on one key. Dropping it ends its thread.
pub struct Watch {
    key: Key,
    unread: Shared,
}

impl Watch {
    /// `unsupported` when `key` is one Windows gives no fixed key code.
    pub fn start(key: Key) -> Result<Self, Error> {
        let code = virtual_key(key).ok_or_else(|| {
            Error::new(
                ErrorCode::Unsupported,
                format!(
                    "on Windows the watched key is a named key, a letter from a to z or a digit, \
                     and `{key}` is none of them"
                ),
            )
        })?;
        // SAFETY: the call takes a key code by value and no pointer, and
        // answers for any code.
        let state = move || unsafe { GetAsyncKeyState(code) };
        Ok(Self {
            key,
            unread: spawn(EVERY, state)?,
        })
    }

    /// A watch on `key` whose thread asks `state` in place of the
    /// keyboard, every `every`: what a test tells the platform to watch.
    #[cfg(test)]
    pub(crate) fn scripted(
        key: Key,
        every: Duration,
        state: impl FnMut() -> i16 + Send + 'static,
    ) -> Result<Self, Error> {
        let unread = spawn(every, state)?;
        Ok(Self { key, unread })
    }

    pub const fn key(&self) -> Key {
        self.key
    }

    /// The presses since the last call, oldest first; an error for good
    /// once more went unread than are kept.
    pub fn take(&self) -> Result<Vec<Instant>, Error> {
        let mut unread = self.unread.lock().unwrap_or_else(PoisonError::into_inner);
        unread.take()
    }
}

/// Starts the thread that calls `state`, the key's `GetAsyncKeyState`,
/// once at its start and then once after each sleep of `every`.
pub(crate) fn spawn(
    every: Duration,
    mut state: impl FnMut() -> i16 + Send + 'static,
) -> Result<Shared, Error> {
    let unread = Shared::default();
    let kept = Arc::downgrade(&unread);
    let watch = move || {
        // The first look only says whether the key is down already: a key
        // held since before the watch began is no press, and neither is
        // what its lowest bit remembers from before.
        let mut down = state() < 0;
        loop {
            thread::sleep(every);
            let Some(unread) = kept.upgrade() else {
                return;
            };
            let (pressed, now) = look(down, state());
            down = now;
            if pressed {
                let mut unread = unread.lock().unwrap_or_else(PoisonError::into_inner);
                // A broken watch reports nothing more, so it looks no more.
                if !unread.keep(Instant::now()) {
                    return;
                }
            }
        }
    };
    let started = thread::Builder::new()
        .name("offhand key watch".to_owned())
        .spawn(watch);
    match started {
        Ok(_) => Ok(unread),
        Err(error) => Err(Error::new(
            ErrorCode::Io,
            format!("Windows could not start the thread that watches the key: {error}"),
        )),
    }
}

/// What one answer of `GetAsyncKeyState` says, given whether the key was
/// down at the look before: whether the person pressed it since then, and
/// whether it is down now.
pub(crate) const fn look(was_down: bool, state: i16) -> (bool, bool) {
    // The highest bit: down at this moment.
    let down = state < 0;
    // The lowest bit: pressed since anyone last asked. It catches a tap
    // that began and ended between two looks. Another program that asks
    // about the same key can take the bit first, so it is a second chance
    // and not the rule.
    let tapped = state & 1 != 0;
    (!was_down && (down || tapped), down)
}

/// The virtual-key code of `key`. None for a character whose key depends
/// on the keyboard layout.
pub(crate) fn virtual_key(key: Key) -> Option<i32> {
    let code = match key {
        // The codes of the letter and digit keys are their ASCII codes, the
        // letters in upper case.
        Key::Char(c) if c.is_ascii_alphanumeric() => {
            return u8::try_from(c.to_ascii_uppercase()).ok().map(i32::from);
        }
        Key::Char(_) => return None,
        Key::Named(NamedKey::F(number)) => {
            let code = i32::from(VK_F1.0) + i32::from(number) - 1;
            return (1..=24).contains(&number).then_some(code);
        }
        Key::Named(NamedKey::Enter) => VK_RETURN,
        Key::Named(NamedKey::Tab) => VK_TAB,
        Key::Named(NamedKey::Escape) => VK_ESCAPE,
        Key::Named(NamedKey::Space) => VK_SPACE,
        Key::Named(NamedKey::Backspace) => VK_BACK,
        Key::Named(NamedKey::Delete) => VK_DELETE,
        Key::Named(NamedKey::Insert) => VK_INSERT,
        Key::Named(NamedKey::Home) => VK_HOME,
        Key::Named(NamedKey::End) => VK_END,
        Key::Named(NamedKey::PageUp) => VK_PRIOR,
        Key::Named(NamedKey::PageDown) => VK_NEXT,
        Key::Named(NamedKey::Up) => VK_UP,
        Key::Named(NamedKey::Down) => VK_DOWN,
        Key::Named(NamedKey::Left) => VK_LEFT,
        Key::Named(NamedKey::Right) => VK_RIGHT,
    };
    Some(i32::from(code.0))
}
