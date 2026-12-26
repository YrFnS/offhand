//! How the scripted desktop places its windows, and what it was asked to
//! change about them.

use super::{FakePlatform, Received};
use crate::actions::WindowChange;
use crate::error::Error;
use crate::perception::Bounds;
use crate::platform::{Ahead, MadeBy, Placed, WindowHandle, WindowState};

/// How the scripted desktop answers a request to bring a window to the
/// front.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FrontRule {
    /// It brings the window there, whoever asks.
    #[default]
    Gives,
    /// Only once offhand has posted an input event of its own, as a real
    /// desktop does for a program that is not in front itself.
    AfterInput,
    Never,
}

#[derive(Debug, Default)]
pub(super) struct Placing {
    asked: Vec<(WindowHandle, WindowChange)>,
    /// Each window that is minimized or maximized, with the rectangle it
    /// goes back to.
    folded: Vec<(WindowHandle, WindowState, Bounds)>,
    front: FrontRule,
    /// The least and the most width and height a window takes.
    sizes: Option<((u32, u32), (u32, u32))>,
    /// Whether every window takes no change at all.
    stuck: bool,
    /// What `Platform::restore_takes_front` answers.
    back_in_front: bool,
    /// Every window that was asked to close, and those that then stay.
    closed: Vec<WindowHandle>,
    stays: Vec<WindowHandle>,
    /// Who made a window, where a test says so.
    made: Vec<(WindowHandle, MadeBy)>,
    /// What another process holds a yes to.
    ahead: Option<Ahead>,
}

impl FakePlatform {
    /// Scripts who made the window that has the handle `window` from now on.
    pub fn set_made_by(&mut self, window: WindowHandle, made: MadeBy) {
        self.placing.made.retain(|(of, _)| *of != window);
        self.placing.made.push((window, made));
    }

    /// What `Platform::made_by` answers: that nobody knows, unless a test
    /// said, and that nothing has the handle where no window is scripted.
    pub(super) fn maker_of(&self, window: WindowHandle) -> MadeBy {
        if self.tree(window).is_err() && !self.hidden.contains(&window) {
            return MadeBy::Gone;
        }
        let mut made = self.placing.made.iter();
        made.find(|(of, _)| *of == window)
            .map_or(MadeBy::Unknown, |(_, made)| *made)
    }

    /// Scripts the yes another process holds from now on.
    pub fn set_ahead(&mut self, ahead: Option<Ahead>) {
        self.placing.ahead = ahead;
    }

    pub(super) fn ahead_of(&self, window: WindowHandle) -> Option<Ahead> {
        let ahead = self.placing.ahead.as_ref();
        ahead.filter(|ahead| ahead.window == window).cloned()
    }

    /// Every window that was asked to close, oldest first.
    pub fn closed(&self) -> &[WindowHandle] {
        &self.placing.closed
    }

    /// Scripts `window` to stay when it is asked to close, as an app does
    /// that first asks whether to save.
    pub fn stays(&mut self, window: WindowHandle) {
        self.placing.stays.push(window);
    }

    /// What `Platform::close` does: a window that is asked is gone, unless
    /// it `stays`.
    pub(super) fn close_window(&mut self, window: WindowHandle) -> Result<(), Error> {
        self.injected_failure()?;
        self.tree(window)?;
        self.placing.closed.push(window);
        if !self.placing.stays.contains(&window) {
            self.scripted.retain(|(listed, _)| listed.handle != window);
        }
        Ok(())
    }

    /// Every change `window` was asked for, oldest first, each with its
    /// window, whether the desktop made it or not. A look is not listed.
    pub fn window_changes(&self) -> &[(WindowHandle, WindowChange)] {
        &self.placing.asked
    }

    /// Scripts how this desktop answers `WindowChange::Front`. A new fake
    /// gives the front to whoever asks.
    pub const fn set_front_rule(&mut self, rule: FrontRule) {
        self.placing.front = rule;
    }

    /// Scripts the apps of this desktop to hold their windows to a size:
    /// a `Resize` is taken as far as `least` and `most` allow, each a
    /// width and a height, as an app with a smallest window does. The same
    /// two make a window that takes no other size.
    pub const fn set_size_limits(&mut self, least: (u32, u32), most: (u32, u32)) {
        self.placing.sizes = Some((least, most));
    }

    /// Scripts the apps of this desktop to take no change of their
    /// windows, as an app that hangs does: each change is asked, and
    /// listed by `window_changes`, and nothing changes.
    pub const fn set_stuck(&mut self, stuck: bool) {
        self.placing.stuck = stuck;
    }

    /// Scripts this desktop to give a minimized window that is brought
    /// back the front, as an X11 window manager may:
    /// `Platform::restore_takes_front` then says so, and
    /// `WindowChange::Front` brings a minimized window back, in front where
    /// the front rule gives the front.
    pub const fn set_restore_takes_front(&mut self, takes: bool) {
        self.placing.back_in_front = takes;
    }

    pub(super) const fn restores_in_front(&self) -> bool {
        self.placing.back_in_front
    }

    /// What `Platform::window` answers. Unlike every other act, a change
    /// here changes the script: the window is listed from then on as it
    /// was left, so a session reads back what this desktop did and not
    /// what it was asked. A minimized window keeps its rectangle in the
    /// listing and is not the focused one; a maximized one takes the
    /// first scripted display.
    pub(super) fn place(
        &mut self,
        window: WindowHandle,
        to: Option<WindowChange>,
    ) -> Result<Placed, Error> {
        self.tree(window)?;
        let folded = self.placing.folded.iter();
        let held = folded.copied().find(|(of, ..)| *of == window);
        let mut state = held.map_or(WindowState::Normal, |(_, state, _)| state);
        let posted = |received: &Received| matches!(received, Received::Input(_));
        let gives = match self.placing.front {
            FrontRule::Gives => true,
            FrontRule::AfterInput => self.received.iter().any(posted),
            FrontRule::Never => false,
        };
        let screen = self.displays.first().map(|display| display.bounds);
        let (sizes, back) = (self.placing.sizes, self.placing.back_in_front);
        let listed = self.scripted.iter_mut().map(|(listed, _)| listed);
        let mut listed: Vec<_> = listed.collect();
        let at = listed.iter().position(|listed| listed.handle == window);
        let at = at.expect("`tree` found the window");
        let normal = held.map_or(listed[at].bounds, |(.., normal)| normal);
        if let Some(change) = to {
            self.placing.asked.push((window, change));
        }
        if let Some(change) = to.filter(|_| !self.placing.stuck) {
            let normal_now = state == WindowState::Normal;
            match change {
                WindowChange::Front if gives && (back || state != WindowState::Minimized) => {
                    // A minimized window comes back, and as neither.
                    if state == WindowState::Minimized {
                        state = WindowState::Normal;
                    }
                    for listed in &mut listed {
                        listed.focused = listed.handle == window;
                    }
                }
                WindowChange::Move { x, y } if normal_now => {
                    (listed[at].bounds.x, listed[at].bounds.y) = (x, y);
                }
                WindowChange::Resize { width, height } if normal_now => {
                    let ((least_w, least_h), (most_w, most_h)) =
                        sizes.unwrap_or(((0, 0), (u32::MAX, u32::MAX)));
                    listed[at].bounds.width = width.clamp(least_w, most_w);
                    listed[at].bounds.height = height.clamp(least_h, most_h);
                }
                // Asked of a window that does not take it: nothing is done.
                WindowChange::Front | WindowChange::Move { .. } | WindowChange::Resize { .. } => {}
                WindowChange::Minimize => {
                    state = WindowState::Minimized;
                    listed[at].focused = false;
                }
                WindowChange::Maximize => {
                    state = WindowState::Maximized;
                    listed[at].bounds = screen.unwrap_or(normal);
                }
                WindowChange::Restore => {
                    state = WindowState::Normal;
                    listed[at].bounds = normal;
                }
            }
            self.placing.folded.retain(|(of, ..)| *of != window);
            if state != WindowState::Normal {
                self.placing.folded.push((window, state, normal));
            }
        }
        Ok(Placed {
            state,
            bounds: listed[at].bounds,
            front: listed[at].focused,
        })
    }
}
