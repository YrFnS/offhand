//! The windows a listed window owns: a dialog its app opened from it.
//!
//! The rule: of the windows the window manager manages, one is owned by
//! another when the same process made both and the window that each names
//! in `WM_TRANSIENT_FOR` (ICCCM) leads from the one to the other, past
//! windows of that process alone. Nothing else decides: no type of window,
//! no title. A dialog of another program stays a window of its own, though
//! it may name this one, as a file chooser shown by a desktop portal does.
//!
//! An owned window is not among the windows that are listed, and a window
//! whose dialog has the keyboard is itself said to have it, since the keys
//! go to what the session acts on. The menus and drop-down lists of GTK are
//! no managed windows: its apps have them in the tree of their window. A
//! list they do not have there is owned too (`drop_down`).

use std::collections::HashMap;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{ElementHandle, MadeBy, RawElement, Window, WindowHandle};
use x11rb::protocol::xproto::Window as Id;

use super::errors::unknown;
use super::{ELEMENTS_MOST, LinuxPlatform, gone};
use crate::listed::{Seen, Verdict, judge, same_maker};
use crate::own_desktop::NOTICES;
use crate::point_shows;
use crate::tree;
use crate::tree::Kept;
use crate::window_list::{self, Maker};
use crate::x11::Desktop;

/// How many owners up from a window its owner is looked for. A dialog of a
/// dialog of a window is two.
const OWNERS: usize = 8;

/// The one at the end of the owners of `at`, where `above` has for each the
/// one it is a dialog of. None for one that is a dialog of none, and where
/// the owners go round.
pub(crate) fn owner(at: usize, above: &[Option<usize>]) -> Option<usize> {
    let mut top = at;
    for _ in 0..=OWNERS {
        match above[top] {
            Some(next) => top = next,
            None => return (top != at).then_some(top),
        }
    }
    None
}

/// For each of `made`, its owner among them.
fn owners(desktop: &Desktop, made: &[(Window, Maker)]) -> Result<Vec<Option<usize>>, Error> {
    let mut above = Vec::new();
    for (window, maker) in made {
        let of = match u32::try_from(window.handle.0) {
            Ok(id) => window_list::dialog_of(desktop, id)?.map(u64::from),
            Err(_) => None,
        };
        above.push(made.iter().position(|(other, by)| {
            Some(other.handle.0) == of && same_maker(maker.seen(), by.seen())
        }));
    }
    Ok((0..made.len()).map(|at| owner(at, &above)).collect())
}

/// True when `window` is a dialog of `of`, asked of the server right now.
pub(crate) fn leads(desktop: &Desktop, window: Id, of: Id) -> Result<bool, Error> {
    let mut at = window;
    for _ in 0..OWNERS {
        match window_list::dialog_of(desktop, at)? {
            Some(above) if above == of => {
                let maker = |id| window_list::seen(desktop, id);
                return Ok(same_maker(maker(window)?, maker(of)?));
            }
            Some(above) => at = above,
            None => return Ok(false),
        }
    }
    Ok(false)
}

impl LinuxPlatform {
    /// What `Platform::glance` answers: a snapshot whose handles are kept
    /// nowhere, and which leaves those of the last one as they were.
    pub(super) fn glance_at(&mut self, window: WindowHandle) -> Result<RawElement, Error> {
        if window == NOTICES {
            return self.read_notices(false);
        }
        let handles = std::mem::take(&mut self.handles);
        let read = self.read_window(window);
        self.handles = handles;
        read
    }

    /// The elements of `window`, whose handles are kept.
    // shortcut: each read connects to the bus anew, two or three local
    // handshakes; keep the connection once a timing shows them.
    pub(crate) fn read_window(&mut self, window: WindowHandle) -> Result<RawElement, Error> {
        if window == NOTICES {
            return self.read_notices(true);
        }
        let (mut bus, frame) = self.frame_of(window)?;
        let first = self.next_element;
        let (tree, kept) = tree::read_tree(&mut bus, frame, ELEMENTS_MOST, &mut self.next_element)?;
        self.handles.keep(window.0, first, kept);
        Ok(tree)
    }

    /// What `Platform::made_by` answers. A server that is not asked, or does
    /// not answer, says nothing.
    pub(super) fn maker_of(&self, window: WindowHandle) -> MadeBy {
        let Ok(id) = u32::try_from(window.0) else {
            let shown = window == NOTICES && self.notices_listed().is_some();
            return if shown { MadeBy::Unknown } else { MadeBy::Gone };
        };
        window_list::seen(&self.desktop, id).map_or(MadeBy::Unknown, MadeBy::from)
    }

    /// The window an element is in, and what stands behind its handle.
    /// `stale_ref` for a handle that names nothing now.
    pub(crate) fn kept(&self, element: ElementHandle) -> Result<(u64, &Kept), Error> {
        let kept = self.handles.find(element.0);
        kept.ok_or_else(|| unknown(element))
    }

    /// Fails unless `window` is still the window the latest listing gave
    /// its handle out for.
    pub(crate) fn admit(&self, window: WindowHandle) -> Result<(), Error> {
        let handle = window.0;
        if window == NOTICES && self.notices_listed().is_some() {
            return Err(Error::new(
                ErrorCode::Unsupported,
                "the notifications have no place and no picture; their buttons can be pressed, \
                 and nothing else",
            ));
        }
        // An X id is 32 bits wide: a larger number is no window's.
        let now = match u32::try_from(handle) {
            Ok(id) => window_list::seen(&self.desktop, id)?,
            Err(_) => Seen::Gone,
        };
        match judge(self.listed.get(&handle).copied(), now) {
            Verdict::Same => Ok(()),
            Verdict::Gone => Err(gone(handle)),
            Verdict::Unknown => Err(Error::new(
                ErrorCode::Io,
                format!(
                    "nothing says which process is behind the window {handle}, so nothing \
                     shows that it is still the window that was listed"
                ),
            )),
        }
    }

    /// What `Platform::windows` answers: every managed window that no other
    /// owns, front first.
    pub(super) fn list(&mut self) -> Result<Vec<Window>, Error> {
        let _within = self.looks();
        let made = window_list::made(&self.desktop)?;
        let owners = owners(&self.desktop, &made)?;
        let known = made
            .iter()
            .filter_map(|(window, maker)| match maker.seen() {
                Seen::Owned(owner) => Some((window.handle.0, owner)),
                // Nothing is remembered of such a window, so `admit` lets no
                // call through to it.
                Seen::Gone | Seen::Unknown => None,
            });
        let known: HashMap<_, _> = known.collect();
        // A drop-down list is no managed window, and stays while it is open.
        let open = point_shows::popups(&self.desktop)?;
        self.listed
            .retain(|window, _| open.iter().any(|id| u64::from(*id) == *window));
        self.listed.extend(known);
        // An element is of its window: once that is gone, so is the element.
        self.handles
            .retain(|window| self.listed.contains_key(&window));
        // Nothing is in front on the agent's own desktop.
        let front = made
            .iter()
            .position(|(window, _)| window.focused && self.own.is_none());
        let front = front.map(|at| owners[at].unwrap_or(at));
        let own = made.into_iter().enumerate();
        let own = own.filter(|(at, _)| owners[*at].is_none());
        let own = own.map(|(at, (window, _))| Window {
            focused: front == Some(at),
            ..window
        });
        Ok(own.chain(self.notices_listed()).collect())
    }

    /// What `Platform::owned` answers: the drop-down lists and the dialogs
    /// of the listed window `window`, front first. Their handles are good from here on.
    pub(crate) fn owned_by(&mut self, window: WindowHandle) -> Result<Vec<WindowHandle>, Error> {
        if window == NOTICES {
            return Ok(Vec::new());
        }
        let _within = self.looks();
        self.admit(window)?;
        let made = window_list::made(&self.desktop)?;
        let owners = owners(&self.desktop, &made)?;
        let mut owned = Vec::new();
        for ((dialog, maker), owner) in made.iter().zip(owners) {
            if let (Some(at), Seen::Owned(by)) = (owner, maker.seen())
                && made[at].0.handle == window
            {
                self.listed.insert(dialog.handle.0, by);
                owned.push(dialog.handle);
            }
        }
        let id = u32::try_from(window.0).map_err(|_| gone(window.0))?;
        let lists = self.drop_downs(id)?.into_iter().map(|open| open.list);
        Ok(lists.chain(owned).collect())
    }

    /// What `Platform::owners` answers. The window manager is not asked, so
    /// one that its app has hidden, and which is managed no more, counts too.
    pub(super) fn owners_of(&self, window: WindowHandle) -> Result<Vec<WindowHandle>, Error> {
        let mut owners = Vec::new();
        let Ok(mut at) = u32::try_from(window.0) else {
            return Ok(owners);
        };
        let by = window_list::seen(&self.desktop, at)?;
        for _ in 0..OWNERS {
            let Some(of) = window_list::dialog_of(&self.desktop, at)? else {
                break;
            };
            if !same_maker(by, window_list::seen(&self.desktop, of)?) {
                break;
            }
            owners.push(WindowHandle(of.into()));
            at = of;
        }
        Ok(owners)
    }

    /// What `Platform::keyboard_in` answers.
    pub(super) fn has_keyboard(&mut self, window: WindowHandle) -> Result<WindowHandle, Error> {
        if window == NOTICES {
            return Ok(window);
        }
        let id = u32::try_from(window.0).map_err(|_| gone(window.0))?;
        if let Some(open) = self.drop_downs(id)?.iter().find(|open| open.active) {
            return Ok(open.list);
        }
        let active = window_list::active(&self.desktop)?;
        let active = active.map(|id| WindowHandle(id.into()));
        match active.filter(|active| *active != window) {
            Some(active) if self.owned_by(window)?.contains(&active) => Ok(active),
            Some(_) | None => Ok(window),
        }
    }
}
