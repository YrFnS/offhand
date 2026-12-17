//! A scripted platform, so core is tested with no desktop.

use super::action::ElementAction;
use super::input::InputEvent;
use super::interface::Platform;
use super::tree::{ElementHandle, RawElement};
use super::window::{Window, WindowHandle};
use crate::error::{Error, ErrorCode};

/// One act the fake was asked to perform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Received {
    Action(ElementHandle, ElementAction),
    Input(InputEvent),
}

/// A platform that answers from a script and records what it is told to
/// do. It checks nothing: any handle is accepted by `act`.
#[derive(Debug, Default)]
pub struct FakePlatform {
    scripted: Vec<(Window, RawElement)>,
    received: Vec<Received>,
    failure: Option<Error>,
}

impl FakePlatform {
    pub fn new() -> Self {
        Self::default()
    }

    /// Scripts a window and its tree, in place of any window with the same
    /// handle.
    pub fn set_window(&mut self, window: Window, tree: RawElement) {
        self.scripted.retain(|(old, _)| old.handle != window.handle);
        self.scripted.push((window, tree));
    }

    /// Makes the next call to any `Platform` method fail with `error` and
    /// do nothing else.
    pub fn fail_next(&mut self, error: Error) {
        self.failure = Some(error);
    }

    /// Every action and input event that succeeded, oldest first.
    pub fn received(&self) -> &[Received] {
        &self.received
    }

    fn injected_failure(&mut self) -> Result<(), Error> {
        self.failure.take().map_or(Ok(()), Err)
    }
}

impl Platform for FakePlatform {
    fn windows(&mut self) -> Result<Vec<Window>, Error> {
        self.injected_failure()?;
        Ok(self.scripted.iter().map(|(w, _)| w.clone()).collect())
    }

    fn snapshot(&mut self, window: WindowHandle) -> Result<RawElement, Error> {
        self.injected_failure()?;
        self.scripted
            .iter()
            .find(|(scripted, _)| scripted.handle == window)
            .map(|(_, tree)| tree.clone())
            .ok_or_else(|| {
                Error::new(
                    ErrorCode::StaleRef,
                    format!("no window has the handle {}", window.0),
                )
            })
    }

    fn act(&mut self, element: ElementHandle, action: &ElementAction) -> Result<(), Error> {
        self.injected_failure()?;
        self.received
            .push(Received::Action(element, action.clone()));
        Ok(())
    }

    fn input(&mut self, event: &InputEvent) -> Result<(), Error> {
        self.injected_failure()?;
        self.received.push(Received::Input(event.clone()));
        Ok(())
    }
}
