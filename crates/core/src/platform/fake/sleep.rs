//! How long the session on the scripted desktop has slept, and the
//! screens that come when it has slept long enough.

use std::rc::Rc;
use std::time::Duration;

use super::FakePlatform;
use crate::error::Error;
use crate::platform::{RawElement, Window, WindowHandle};

impl FakePlatform {
    /// A sleep that takes no time and counts what it was asked to sleep.
    /// A test passes it to `Session::with_pause`, so this desktop knows how
    /// long its session has slept.
    pub fn sleeper(&self) -> impl FnMut(Duration) + use<> {
        let slept = Rc::clone(&self.slept);
        move |time| slept.set(slept.get() + time)
    }

    /// A clock that reads how long the session has slept in all through
    /// `sleeper`, and nothing else: a test passes it to
    /// `Session::with_clock`, so a step takes the time its sleeps make up.
    pub fn clock(&self) -> impl FnMut() -> Duration + use<> {
        let slept = Rc::clone(&self.slept);
        move || slept.get()
    }

    /// How long the session has slept in all through `sleeper`.
    pub fn slept(&self) -> Duration {
        self.slept.get()
    }

    /// Scripts that each read of a window takes `time`, which counts as
    /// slept.
    pub fn reads_in(&mut self, time: Duration) {
        self.reading = time;
    }

    /// Makes this a platform that can read a window whole and keep the handles
    /// it gave out, as Windows and Linux can.
    pub const fn glances(&mut self) {
        self.glances = true;
    }

    /// What `Platform::glance` answers. It takes as long as a snapshot.
    pub(super) fn glance_at(&mut self, window: WindowHandle) -> Result<Option<RawElement>, Error> {
        if !self.glances {
            return Ok(None);
        }
        self.injected_failure()?;
        self.slept.set(self.slept.get() + self.reading);
        self.tree(window).cloned().map(Some)
    }

    /// Scripts a screen that is still to come: what `set_window` does, done
    /// once the session has slept `after` in all through `sleeper`.
    pub fn set_window_after(&mut self, after: Duration, window: Window, tree: RawElement) {
        self.later.push((after, window, tree));
    }

    /// Scripts a window that closes: it is listed no more, and reading it
    /// fails, once the session has slept `after` in all through `sleeper`.
    pub fn close_window_after(&mut self, after: Duration, window: WindowHandle) {
        self.closing.push((after, window));
    }
}
