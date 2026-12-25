//! What background mode posts on the agent's own desktop: a click, the wheel,
//! a drag, a text and a key.
//!
//! X has no message that an app takes for the mouse or the keyboard: toolkits
//! pass over an event that another program sent them. So the server of that
//! desktop makes the events itself (XTEST), as it does for drive mode on the
//! person's. It is another server than theirs, with a pointer and a keyboard
//! of its own, so none of it reaches the person's desktop. What holds a post
//! to its one window is done here:
//!
//! - The mouse goes to what is at its point. So it is posted only where the
//!   window shows there, or its own open menu does, and is `refused`
//!   otherwise. What follows the press of a drag goes to the window that took
//!   the press, as X sends it there until the button is up.
//! - Keys go to the element that has the keyboard. So the window is brought
//!   to the front, which there takes the front from nobody, its app is asked
//!   to give the element the keyboard, and nothing is typed unless the app
//!   then says that the element has it (`keyboard::give`).
//! - An open menu takes the keys and the pointer of its whole desktop
//!   (a grab), so it is told to core first (`menu`).
//!
//! Each key and button that goes down is let go of by a guard, also when a
//! request between the two fails.

use std::cell::RefCell;
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::{Button, Modifiers};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Role;
use offhand_core::platform::{
    DragPart, ElementHandle, InputEvent, InputKey, Modifier, Posted, WindowHandle,
};
use x11rb::protocol::xproto::{ClientMessageEvent, ConnectionExt as _, EventMask};

use super::NOTICES;
use crate::keyboard;
use crate::lend::Lends;
use crate::platform::{ELEMENTS_MOST, LinuxPlatform, gone, leads};
use crate::typing::{Typing, Undo};
use crate::window_request::SOURCE_TOOL;
use crate::x11::{Desktop, lost};
use crate::{input, stacking, window_list};

/// The wait between two looks at which window has the keyboard.
const LOOK: Duration = Duration::from_millis(5);
fn refused(message: impl Into<String>) -> Error {
    Error::new(ErrorCode::Refused, message)
}

impl LinuxPlatform {
    /// What `Platform::post` does on the agent's own desktop.
    pub(crate) fn post_own(&mut self, window: WindowHandle, what: &Posted) -> Result<(), Error> {
        if self.own.is_none() {
            return Err(Error::new(
                ErrorCode::Unsupported,
                "input is posted to one window on the agent's own desktop only",
            ));
        }
        self.admit(window)?;
        if let Posted::Held { modifiers, what } = what {
            return self.holding(window, *modifiers, what);
        }
        self.posted(window, what)
    }

    /// Posts `what` with `modifiers` held down, and lets go of them however
    /// it ends.
    fn holding(
        &mut self,
        window: WindowHandle,
        modifiers: Modifiers,
        what: &Posted,
    ) -> Result<(), Error> {
        // The element gets the keyboard first: an app can take the key that
        // comes with it for a shortcut.
        self.ready(window, what)?;
        self.held_down(modifiers, what)
    }

    /// The same for what is ready to be posted.
    pub(super) fn held_down(&mut self, modifiers: Modifiers, what: &Posted) -> Result<(), Error> {
        let held = [
            (modifiers.ctrl, Modifier::Ctrl),
            (modifiers.alt, Modifier::Alt),
            (modifiers.shift, Modifier::Shift),
            (modifiers.meta, Modifier::Meta),
        ];
        let held: Vec<InputKey> = held
            .into_iter()
            .filter_map(|(held, key)| held.then_some(InputKey::Modifier(key)))
            .collect();
        let (desktop, lends) = (&self.desktop, RefCell::new(&mut self.lends));
        let down = RefCell::new(Vec::new());
        let up = Undo::new(|| {
            let mut all = Ok(());
            for key in down.borrow_mut().drain(..).rev() {
                let event = InputEvent::KeyUp(key);
                let post = || lends.borrow_mut().post(desktop, &event);
                all = all.and(post().or_else(|_| post()));
            }
            all
        });
        for key in held {
            // Its release is owed also where the press failed.
            down.borrow_mut().push(key);
            lends
                .borrow_mut()
                .post(desktop, &InputEvent::KeyDown(key))?;
        }
        let done = send(desktop, &mut lends.borrow_mut(), what);
        up.now().and(done)
    }

    fn posted(&mut self, window: WindowHandle, what: &Posted) -> Result<(), Error> {
        self.ready(window, what)?;
        match what {
            Posted::Text { text, .. } => {
                self.lends.recover(&self.desktop, false)?;
                let typing = Typing::plan(&self.desktop, &mut self.lends, text)?;
                typing.post(&self.desktop, &mut self.lends, None, self.typing_pause)
            }
            Posted::Drag { x, y, part } => self.dragged(window, (*x, *y), *part),
            Posted::Click { .. } | Posted::Wheel { .. } | Posted::Key { .. } => {
                self.lends.give_back(&self.desktop, false)?;
                send(&self.desktop, &mut self.lends, what)
            }
            Posted::Held { .. } => Err(refused("a post holds its modifiers once")),
        }
    }

    /// Fails unless `what` would go to `window`: brought to the front, with
    /// the element that is to get the keys holding the keyboard, or showing
    /// at the point the mouse goes to.
    fn ready(&mut self, window: WindowHandle, what: &Posted) -> Result<(), Error> {
        match what {
            Posted::Text { to, .. } | Posted::Key { to, .. } => {
                self.comes_front(window)?;
                self.gives_keyboard(window, *to)
            }
            Posted::Click { x, y, .. }
            | Posted::Drag {
                x,
                y,
                part: DragPart::Press,
            } => {
                self.comes_front(window)?;
                self.takes_mouse(window, *x, *y)
            }
            Posted::Wheel { x, y, .. } => {
                self.takes_mouse(window, *x, *y)?;
                let under = self.element_under(window, *x, *y, false);
                let list = under.ok().and_then(|mut under| under.pop());
                if list.is_some_and(|under| under.role == Role::ComboBox) {
                    return Err(refused(
                        "the wheel over a closed list would choose from it, and was not turned; \
                         `set` chooses an option by its name",
                    ));
                }
                Ok(())
            }
            // To the window that took the press, wherever the point is.
            Posted::Drag { .. } | Posted::Held { .. } => Ok(()),
        }
    }

    /// `refused` where another window than `window` or its own open menu
    /// shows at the point.
    fn takes_mouse(&mut self, window: WindowHandle, x: i32, y: i32) -> Result<(), Error> {
        if self.shows(window, x, y)? || self.popup(window, x, y)? {
            return Ok(());
        }
        Err(refused(format!(
            "another window shows at the point {x},{y}, or none, so nothing was posted there; \
             observe the window again, which brings it to the front"
        )))
    }

    /// Brings `window` to the front of the agent's own desktop, where it is
    /// not there and none of its dialogs is, and waits until it is active.
    pub(crate) fn comes_front(&mut self, window: WindowHandle) -> Result<(), Error> {
        let id = u32::try_from(window.0).map_err(|_| gone(window.0))?;
        // One that is active is let be: raised again, it would come over the
        // menu it has open.
        if window_list::active(&self.desktop)? == Some(id) {
            return Ok(());
        }
        let until = Instant::now() + self.request;
        let conn = self.desktop.conn();
        let kind = self.desktop.atoms._NET_ACTIVE_WINDOW;
        let event = ClientMessageEvent::new(32, id, kind, [SOURCE_TOOL, 0, 0, 0, 0]);
        let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        let sent = conn.send_event(false, self.desktop.root, mask, event);
        sent.map_err(lost)?.check().map_err(lost)?;
        while window_list::active(&self.desktop)? != Some(id) {
            if Instant::now() >= until {
                return Err(refused(
                    "the window did not come to the front of the agent's own desktop, so nothing \
                     was posted to it",
                ));
            }
            sleep(LOOK);
        }
        Ok(())
    }

    /// On the agent's own desktop, brings `window` forward for a reading, where neither it nor a dialog
    /// of it is in front: what was read is what the next click goes to.
    pub(crate) fn comes_forward(&mut self, window: WindowHandle) -> Result<(), Error> {
        if self.own.is_none() || window == NOTICES {
            return Ok(());
        }
        let id = u32::try_from(window.0).map_err(|_| gone(window.0))?;
        self.admit(window)?;
        let front = window_list::active(&self.desktop)?;
        let is_its = match front {
            Some(front) => front == id || leads(&self.desktop, front, id)?,
            None => false,
        };
        // A minimized window stays so: reading one does not bring it back.
        let there = stacking::look(&self.desktop, id)?.is_some_and(|placed| placed.viewable);
        if is_its || !there {
            return Ok(());
        }
        self.comes_front(window)
    }

    /// Has the app of `window` give the element `to` the keyboard, and fails
    /// unless it then says that it has it.
    fn gives_keyboard(&mut self, window: WindowHandle, to: ElementHandle) -> Result<(), Error> {
        let (of, kept) = self.kept(to)?;
        if of != window.0 {
            return Err(refused(
                "the element is in another window than the one the keys go to, so nothing was \
                 typed",
            ));
        }
        let kept = kept.clone();
        let (mut bus, frame) = self.frame_of(window)?;
        keyboard::give(&mut bus, (&frame, ELEMENTS_MOST), &kept, true)
    }

    /// One part of a drag. A letting go takes the pointer back to where the
    /// button went down and lets go of the button beside the window, or
    /// there where the window fills the screen.
    fn dragged(
        &mut self,
        window: WindowHandle,
        at: (i32, i32),
        part: DragPart,
    ) -> Result<(), Error> {
        let (left, desktop) = (Button::Left, &self.desktop);
        let to = |(x, y)| input::post(desktop, &InputEvent::PointerMove { x, y });
        let up = || {
            let up = InputEvent::ButtonUp(left);
            input::post(desktop, &up).or_else(|_| input::post(desktop, &up))
        };
        match part {
            DragPart::Press => {
                to(at)?;
                let pressed = input::post(desktop, &InputEvent::ButtonDown(left));
                // One that failed may have gone down all the same.
                pressed.or_else(|error| up().and(Err(error)))
            }
            DragPart::Move => to(at),
            DragPart::Release => {
                if !self.menus()?.is_empty() {
                    return Err(refused(
                        "a menu has opened, and would take the button that comes up for a choice",
                    ));
                }
                to(at)?;
                up()
            }
            DragPart::LetGo => {
                let moved = to(at);
                let beside = beside(desktop, window).ok().flatten();
                let moved = moved.and(beside.map_or(Ok(()), to));
                up().and(moved)
            }
        }
    }
}

/// A point of the screen that is not in `window`, or None where it fills it.
fn beside(desktop: &Desktop, window: WindowHandle) -> Result<Option<(i32, i32)>, Error> {
    let id = u32::try_from(window.0).map_err(|_| gone(window.0))?;
    let (Some(screen), Some(window)) = (
        stacking::look(desktop, desktop.root)?,
        stacking::look(desktop, id)?,
    ) else {
        return Ok(None);
    };
    let (inner, outer) = (window.outer, screen.inner);
    let (right, bottom) = (
        i32::try_from(outer.width).unwrap_or(i32::MAX) - 1,
        i32::try_from(outer.height).unwrap_or(i32::MAX) - 1,
    );
    let holds = |(x, y): (i32, i32)| {
        let point = offhand_core::perception::Bounds {
            x,
            y,
            width: 1,
            height: 1,
        };
        stacking::overlap(inner, point).is_some()
    };
    let corners = [(0, 0), (right, 0), (0, bottom), (right, bottom)];
    Ok(corners.into_iter().find(|at| !holds(*at)))
}

/// Posts a click, the wheel or one key, whole.
pub(super) fn send(desktop: &Desktop, lends: &mut Lends, what: &Posted) -> Result<(), Error> {
    match what {
        Posted::Click { x, y, button, .. } => {
            input::post(desktop, &InputEvent::PointerMove { x: *x, y: *y })?;
            let up = || input::post(desktop, &InputEvent::ButtonUp(*button));
            let up = Undo::new(|| up().or_else(|_| up()));
            input::post(desktop, &InputEvent::ButtonDown(*button))?;
            up.now()
        }
        Posted::Wheel {
            x,
            y,
            direction,
            amount,
        } => {
            input::post(desktop, &InputEvent::PointerMove { x: *x, y: *y })?;
            let (direction, amount) = (*direction, *amount);
            input::post(desktop, &InputEvent::Wheel { direction, amount })
        }
        Posted::Key { key, .. } => {
            let key = InputKey::Key(*key);
            let lends = RefCell::new(lends);
            let up = || lends.borrow_mut().post(desktop, &InputEvent::KeyUp(key));
            let up = Undo::new(|| up().or_else(|_| up()));
            lends
                .borrow_mut()
                .post(desktop, &InputEvent::KeyDown(key))?;
            up.now()
        }
        Posted::Text { .. } | Posted::Drag { .. } | Posted::Held { .. } => Err(Error::new(
            ErrorCode::Unsupported,
            "a text and a drag are posted with nothing held down",
        )),
    }
}
