//! What a run is given: its task and the settings that bound it.

use crate::config::{Limits, Run, ScreenshotSettings};

/// A task and the settings that bound it.
#[derive(Clone, Copy)]
pub struct Task<'a> {
    /// The task, in the person's words.
    pub words: &'a str,
    pub run: &'a Run,
    /// The session's own limits: how much of a window a look prints, and
    /// how many lines one reply may hold.
    pub limits: &'a Limits,
    /// The app of the window the session had before the task started, as
    /// the platform lists it. None for a session with no window yet: it
    /// learns the app of the window `run` is given.
    pub app: Option<&'a str>,
    /// How the pictures of a window with little to read are taken, for a
    /// model that takes them. None: no picture is (see `pictured`).
    pub pictures: Option<&'a ScreenshotSettings>,
    /// Whether a task that is one plain command runs with no model.
    pub plain: bool,
    /// What the person typed since it was last asked: a task that takes the
    /// place of the one that is worked on, from the next step on.
    pub typed: &'a dyn Fn() -> Option<String>,
}
