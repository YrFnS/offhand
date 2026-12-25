//! Where the pixels of a window are right now: in a picture of its own that
//! the server keeps, or on the screen with nothing over them, or nowhere.
//! Every request here only reads, but for the one that gives a name to the
//! server's picture of a window, which changes nothing a person or an app
//! can see, and the name is given back.
//!
//! The server draws a window straight onto the screen unless a program,
//! as a rule a compositing manager, redirected it (the Composite
//! extension): then the server keeps the window, with all that is inside
//! it, in a pixmap of its own, whole, whatever is in front of it and
//! wherever it is. `NameWindowPixmap` answers for a redirected window and
//! fails for any other, so it is the server's own word on which a window
//! is. A window manager puts its frame around a window, and it is the frame
//! that is redirected: each window from the one asked about up to the root
//! is tried.
//!
//! A window that no pixmap holds shows on the screen only where no other
//! window is in front. The server keeps the children of a window from the
//! one at the back to the one in front (`QueryTree`), so what can be in
//! front of a window are the later children of its parent, and of each
//! parent above, up to the one whose pixmap is read or to the root. One of
//! them that is mapped, is drawn and reaches into the window's rectangle
//! covers it, but for the window's own menus, lists and tips
//! (`point_shows::is_popup_of`): they are a part of what the window shows,
//! and are in its picture where they lie over it. A window cut to a shape counts by its whole rectangle, so one
//! that only seems to lie over the window refuses the picture too.
//!
//! A compositing manager draws the screen itself, and may draw it into the
//! Composite overlay window, which `QueryTree` does not list: there the
//! screen can hold the overlay's pixels over a window that no listed window
//! covers. So while a program owns the selection `_NET_WM_CM_Sn` (EWMH: a
//! compositing manager runs on screen n), the screen is not read for a
//! window, and a window of which the server names no pixmap has no picture.
//! The overlay window itself is not asked for. A program that draws on the
//! overlay window and owns no such selection is not seen, and what it draws
//! over a window can be in that window's picture.

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Bounds;
use x11rb::connection::Connection;
use x11rb::errors::ConnectionError;
use x11rb::protocol::composite::ConnectionExt as _;
use x11rb::protocol::xproto::{
    ConnectionExt as _, Drawable, MapState, Pixmap, QueryTreeReply, Visualid, Window as Id,
    WindowClass,
};

use crate::platform::gone;
use crate::point_shows::is_popup_of;
use crate::x11::{Desktop, lost, there};

/// The newest version of the Composite extension offhand knows; the one
/// request of it sent here, `NameWindowPixmap`, came with 0.2.
const COMPOSITE: (u32, u32) = (0, 4);

/// One window as the server has it at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Placed {
    /// Whether it is mapped, and every window it is inside too.
    pub(crate) viewable: bool,
    /// Whether it hides what is behind it: it is mapped and is drawn.
    hides: bool,
    pub(crate) visual: Visualid,
    /// What the window draws in, on the root window.
    pub(crate) inner: Bounds,
    /// The same with the border the server draws around it.
    pub(crate) outer: Bounds,
}

/// The window `id` names. None when it is gone.
pub(crate) fn look(desktop: &Desktop, id: Id) -> Result<Option<Placed>, Error> {
    let conn = desktop.conn();
    let kind = conn.get_window_attributes(id).map_err(lost)?;
    let size = conn.get_geometry(id).map_err(lost)?;
    let corner = conn.translate_coordinates(id, desktop.root, 0, 0);
    let corner = corner.map_err(lost)?;
    let (Some(kind), Some(size), Some(corner)) = (
        there(kind.reply())?,
        there(size.reply())?,
        there(corner.reply())?,
    ) else {
        return Ok(None);
    };
    let inner = Bounds {
        x: corner.dst_x.into(),
        y: corner.dst_y.into(),
        width: size.width.into(),
        height: size.height.into(),
    };
    let border = u32::from(size.border_width);
    Ok(Some(Placed {
        viewable: kind.map_state == MapState::VIEWABLE,
        hides: kind.map_state != MapState::UNMAPPED && kind.class != WindowClass::INPUT_ONLY,
        visual: kind.visual,
        inner,
        outer: Bounds {
            x: inner.x.saturating_sub_unsigned(border),
            y: inner.y.saturating_sub_unsigned(border),
            width: inner.width + 2 * border,
            height: inner.height + 2 * border,
        },
    }))
}

/// The part two rectangles share. None when they share no pixel.
pub(crate) fn overlap(one: Bounds, other: Bounds) -> Option<Bounds> {
    let end = |start: i32, size: u32| i64::from(start) + i64::from(size);
    let (x, y) = (one.x.max(other.x), one.y.max(other.y));
    let right = end(one.x, one.width).min(end(other.x, other.width));
    let bottom = end(one.y, one.height).min(end(other.y, other.height));
    let size = |end: i64, start: i32| u32::try_from(end - i64::from(start)).ok();
    Some(Bounds {
        x,
        y,
        width: size(right, x).filter(|&width| width > 0)?,
        height: size(bottom, y).filter(|&height| height > 0)?,
    })
}

/// What holds the pixels of a window.
pub(crate) struct Holder {
    /// The pixmap the server keeps the window in, or the root window: the
    /// screen.
    pub(crate) drawable: Drawable,
    /// The visual its pixels are laid out by.
    pub(crate) visual: Visualid,
    /// The part of the desktop whose pixels it holds.
    pub(crate) place: Bounds,
    /// The name this connection gave the pixmap, to be given back.
    named: Option<Pixmap>,
}

impl Holder {
    /// Gives back the name of the server's pixmap. The pixmap is the
    /// server's own and stays.
    pub(crate) fn release(self, desktop: &Desktop) {
        if let Some(pixmap) = self.named {
            // A name not given back goes when the connection closes.
            _ = desktop.conn().free_pixmap(pixmap);
            _ = desktop.conn().flush();
        }
    }
}

/// The pixmap the server keeps the window `id` in, under a new name, when
/// the window is redirected. None for a window drawn onto the screen or
/// into the pixmap of a window around it.
fn kept(desktop: &Desktop, id: Id) -> Result<Option<Pixmap>, Error> {
    let conn = desktop.conn();
    let pixmap = conn.generate_id().map_err(lost)?;
    let named = conn.composite_name_window_pixmap(id, pixmap);
    Ok(there(named.map_err(lost)?.check())?.map(|()| pixmap))
}

/// Whether a compositing manager runs on the screen of `desktop`: a
/// program owns the selection `_NET_WM_CM_Sn`, n the number of the screen.
pub(crate) fn composited(desktop: &Desktop) -> Result<bool, Error> {
    let conn = desktop.conn();
    let mut screens = conn.setup().roots.iter();
    let screen = screens.position(|screen| screen.root == desktop.root);
    let screen = screen.expect("the connection was opened on one of the server's screens");
    // A name the server never heard of is one no program owns.
    let name = format!("_NET_WM_CM_S{screen}");
    let named = conn.intern_atom(true, name.as_bytes()).map_err(lost)?;
    let atom = named.reply().map_err(lost)?.atom;
    if atom == x11rb::NONE {
        return Ok(false);
    }
    let owner = conn.get_selection_owner(atom).map_err(lost)?;
    Ok(owner.reply().map_err(lost)?.owner != x11rb::NONE)
}

/// The error for a window of which a compositing manager draws the screen
/// and the server names no pixmap.
fn composited_over(id: Id) -> Error {
    Error::new(
        ErrorCode::Unsupported,
        format!(
            "a compositing manager draws this screen, and the X server keeps no picture of the \
             window {id} that can be read, so the screen where it shows may hold what the \
             manager draws over it; take the display, which shows what the screen shows"
        ),
    )
}

/// The error for a window with another in front of it.
fn covered(id: Id) -> Error {
    Error::new(
        ErrorCode::Unsupported,
        format!(
            "another window is in front of the window {id}, and this desktop keeps no picture \
             of a covered window (nothing redirects it, as a compositing manager would); bring \
             it to the front, or take the display, which shows what is in front too"
        ),
    )
}

/// What holds the pixels of the window `id`, which is `window` and is
/// viewable: the pixmap the server keeps it or a window around it in, or
/// the screen, when no window but its own menus is in front of it and no
/// compositing manager runs. `unsupported` when neither holds them.
pub(crate) fn holder(desktop: &Desktop, id: Id, window: Placed) -> Result<Holder, Error> {
    let conn = desktop.conn();
    let gone = || gone(id.into());
    // A server without the extension redirects no window.
    let redirects = match conn.composite_query_version(COMPOSITE.0, COMPOSITE.1) {
        Ok(asked) => there(asked.reply())?.is_some(),
        Err(ConnectionError::UnsupportedExtension) => false,
        Err(error) => return Err(lost(error)),
    };
    // The screen is not read under a compositing manager, so what is in
    // front of the window there does not matter.
    let composited = composited(desktop)?;
    let tree = |of: Id| -> Result<Option<QueryTreeReply>, Error> {
        there(conn.query_tree(of).map_err(lost)?.reply())
    };
    // The window whose pixmap is looked for, which is the one asked about
    // or one around it, and the window that one is in.
    let (mut node, mut at) = (id, window);
    let mut parent = tree(id)?.ok_or_else(gone)?.parent;
    loop {
        if redirects && let Some(pixmap) = kept(desktop, node)? {
            // The pixmap starts at the outer corner of `node`, and the
            // window asked about is at one place inside `node` wherever
            // the two are on the desktop.
            let inside = conn.translate_coordinates(id, node, 0, 0).map_err(lost)?;
            let Some(inside) = there(inside.reply())? else {
                _ = conn.free_pixmap(pixmap);
                return Err(gone());
            };
            let border = (at.inner.x - at.outer.x, at.inner.y - at.outer.y);
            return Ok(Holder {
                drawable: pixmap,
                visual: at.visual,
                place: Bounds {
                    x: window.inner.x - i32::from(inside.dst_x) - border.0,
                    y: window.inner.y - i32::from(inside.dst_y) - border.1,
                    ..at.outer
                },
                named: Some(pixmap),
            });
        }
        let up = tree(parent)?.ok_or_else(gone)?;
        let front = up.children.iter().skip_while(|&&child| child != node);
        for &other in front.skip(1).filter(|_| !composited) {
            let covers =
                |other: Placed| other.hides && overlap(other.outer, window.inner).is_some();
            // One that went away meanwhile covers nothing.
            if look(desktop, other)?.is_some_and(covers) && !is_popup_of(desktop, other, id)? {
                return Err(covered(id));
            }
        }
        if parent == desktop.root && composited {
            return Err(composited_over(id));
        }
        if parent == desktop.root {
            let root = look(desktop, parent)?.ok_or_else(gone)?;
            return Ok(Holder {
                drawable: parent,
                visual: root.visual,
                place: root.inner,
                named: None,
            });
        }
        // The root of another screen of the server: no window of this one.
        if up.parent == x11rb::NONE {
            return Err(gone());
        }
        at = look(desktop, parent)?.ok_or_else(gone)?;
        (node, parent) = (parent, up.parent);
    }
}
