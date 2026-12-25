//! Which top-level window shows at a screen point: the one the X server
//! has on top there, which is the one a click at the point goes to.
//!
//! The answer is the server's own stacking and nothing offhand lists: the
//! children of the root window, from the one at the back to the one in
//! front (`QueryTree`). Every one of them that is mapped and whose
//! rectangle, with its border, holds the point counts as being there, the
//! window manager's frames, override-redirect windows (menus, tooltips,
//! drag icons), windows with no `_NET_WM_PID`, windows offhand does not
//! list (its own question, any window with the mark) and input-only
//! windows among them. The front-most of those is the window that shows.
//! `window` shows when it is that one, or is inside it: a window
//! manager's frame around `window` is `window`, and one around another
//! client is that client's.
//!
//! Three things the rectangle cannot say, each counted as covering, so the
//! answer errs to `false`: a window cut to a shape (the Shape extension is
//! not among the features x11rb is built with here) covers its whole
//! rectangle; a window drawn by a compositing manager with transparent
//! pixels covers them too; and the window's own shaped-out corners count as
//! `window`'s. A window on another workspace or minimized is unmapped, so
//! it covers nothing and is itself not on top anywhere. A point off the
//! screen shows no window, whatever rectangle holds it. The stack is read
//! while others change it, with no server grab (a grab stalls every
//! client): a window that came or went between two requests is a race the
//! answer cannot rule out, and one that went is passed over.

use offhand_core::error::Error;
use offhand_core::perception::Bounds;
use x11rb::protocol::xproto::{ConnectionExt as _, MapState, Window as Id};

use crate::listed::same_maker;
use crate::overlay;
use crate::platform::gone;
use crate::stacking::overlap;
use crate::window_list;
use crate::x11::{Desktop, lost, there};

/// How many menus deep one is looked for.
const POPUPS: usize = 8;

/// One child of the root window as the server has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Slot {
    pub(crate) id: Id,
    /// Mapped: the server draws it, or would, whatever is in front.
    pub(crate) mapped: bool,
    /// Override-redirect: no window manager manages it, as a menu.
    pub(crate) popup: bool,
    /// Its rectangle with its border, on the screen.
    pub(crate) place: Bounds,
}

/// The front-most of `stack` (from the back to the front) that is mapped
/// and holds the point (`x`, `y`).
pub(crate) fn top_at(stack: &[Slot], x: i32, y: i32) -> Option<Id> {
    let point = Bounds {
        x,
        y,
        width: 1,
        height: 1,
    };
    let holds = |slot: &&Slot| slot.mapped && overlap(slot.place, point).is_some();
    stack.iter().rev().find(holds).map(|slot| slot.id)
}

/// The rectangle of a window with its border. The server gives a window's
/// corner as that of its border, and its size without the border.
pub(crate) fn place_of(corner: (i16, i16), size: (u16, u16), border: u16) -> Bounds {
    let border = u32::from(border);
    Bounds {
        x: corner.0.into(),
        y: corner.1.into(),
        width: u32::from(size.0) + 2 * border,
        height: u32::from(size.1) + 2 * border,
    }
}

/// The children of the root window, from the back to the front.
fn stack(desktop: &Desktop) -> Result<Vec<Slot>, Error> {
    let conn = desktop.conn();
    let tree = conn.query_tree(desktop.root).map_err(lost)?;
    let children = tree.reply().map_err(lost)?.children;
    let mut asked = Vec::with_capacity(children.len());
    for &id in &children {
        let kind = conn.get_window_attributes(id).map_err(lost)?;
        asked.push((id, kind, conn.get_geometry(id).map_err(lost)?));
    }
    let mut stack = Vec::with_capacity(asked.len());
    for (id, kind, size) in asked {
        // One that went away meanwhile covers nothing.
        let (Some(kind), Some(size)) = (there(kind.reply())?, there(size.reply())?) else {
            continue;
        };
        stack.push(Slot {
            id,
            // A click goes through an overlay of offhand's to what is below.
            mapped: kind.map_state != MapState::UNMAPPED
                && !(kind.override_redirect && overlay::is_one(desktop, id)?),
            popup: kind.override_redirect,
            place: place_of(
                (size.x, size.y),
                (size.width, size.height),
                size.border_width,
            ),
        });
    }
    Ok(stack)
}

/// The child of the root window that `id` is, or is inside: the window
/// itself with no window manager, the manager's frame with one. `parent`
/// says the parent of a window, None when it is gone. `stale_ref` when
/// `id` or a window above it is gone, or the line ends at no root.
pub(crate) fn top_from(
    root: Id,
    id: Id,
    mut parent: impl FnMut(Id) -> Result<Option<Id>, Error>,
) -> Result<Id, Error> {
    let mut at = id;
    loop {
        let up = parent(at)?.ok_or_else(|| gone(id.into()))?;
        if up == root {
            return Ok(at);
        }
        // The window is a root itself, or of another screen.
        if up == x11rb::NONE {
            return Err(gone(id.into()));
        }
        at = up;
    }
}

fn top_of(desktop: &Desktop, id: Id) -> Result<Id, Error> {
    let conn = desktop.conn();
    top_from(desktop.root, id, |at| {
        let up = there(conn.query_tree(at).map_err(lost)?.reply())?;
        Ok(up.map(|up| up.parent))
    })
}

/// Whether the point is a pixel of a screen `width` by `height` pixels:
/// a window reaches beyond the screen, a click does not.
pub(crate) fn on_screen(width: u16, height: u16, x: i32, y: i32) -> bool {
    (0..i32::from(width)).contains(&x) && (0..i32::from(height)).contains(&y)
}

/// The windows on the screen that no window manager manages, front first.
pub(crate) fn popups(desktop: &Desktop) -> Result<Vec<Id>, Error> {
    let stack = stack(desktop)?.into_iter().rev();
    let open = stack.filter(|slot| slot.mapped && slot.popup);
    Ok(open.map(|slot| slot.id).collect())
}

/// The menu or the drop-down list of the window `id` that shows at (`x`,
/// `y`) now, if one does (`is_popup_of`).
pub(crate) fn popup(desktop: &Desktop, id: Id, x: i32, y: i32) -> Result<Option<Id>, Error> {
    let Some(top) = top_at(&stack(desktop)?, x, y) else {
        return Ok(None);
    };
    Ok(is_popup_of(desktop, top, id)?.then_some(top))
}

/// Whether `popup` is a menu, a list or a tip of the window `id`: a window
/// that no window manager manages, of the process of `id`, that names in
/// `WM_TRANSIENT_FOR` `id` or another such window of `id`, as the menu a
/// submenu is of.
pub(crate) fn is_popup_of(desktop: &Desktop, mut popup: Id, id: Id) -> Result<bool, Error> {
    let maker = window_list::seen(desktop, id)?;
    for _ in 0..POPUPS {
        let kind = desktop.conn().get_window_attributes(popup).map_err(lost)?;
        let loose = there(kind.reply())?.is_some_and(|kind| kind.override_redirect);
        if !loose || !same_maker(window_list::seen(desktop, popup)?, maker) {
            return Ok(false);
        }
        match window_list::dialog_of(desktop, popup)? {
            Some(of) if of == id => return Ok(true),
            Some(of) => popup = of,
            None => return Ok(false),
        }
    }
    Ok(false)
}

/// Whether the window `id` is the one that shows at (`x`, `y`) now.
pub(crate) fn shows(desktop: &Desktop, id: Id, x: i32, y: i32) -> Result<bool, Error> {
    let top = top_of(desktop, id)?;
    let screen = desktop.conn().get_geometry(desktop.root).map_err(lost)?;
    let screen = screen.reply().map_err(lost)?;
    if !on_screen(screen.width, screen.height, x, y) {
        return Ok(false);
    }
    Ok(top_at(&stack(desktop)?, x, y) == Some(top))
}
