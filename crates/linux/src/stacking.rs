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
//! covers it. A window cut to a shape counts by its whole rectangle, so one
//! that only seems to lie over the window refuses the picture too.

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
    /// True when the pixels are the window's own, kept by the server, and
    /// not what the screen shows where the window is.
    pub(crate) const fn kept(&self) -> bool {
        self.named.is_some()
    }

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
/// the screen, when no window is in front of it. `unsupported` when one is.
pub(crate) fn holder(desktop: &Desktop, id: Id, window: Placed) -> Result<Holder, Error> {
    let conn = desktop.conn();
    let gone = || gone(id.into());
    // A server without the extension redirects no window.
    let redirects = match conn.composite_query_version(COMPOSITE.0, COMPOSITE.1) {
        Ok(asked) => there(asked.reply())?.is_some(),
        Err(ConnectionError::UnsupportedExtension) => false,
        Err(error) => return Err(lost(error)),
    };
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
        for &other in front.skip(1) {
            let covers =
                |other: Placed| other.hides && overlap(other.outer, window.inner).is_some();
            // One that went away meanwhile covers nothing.
            if look(desktop, other)?.is_some_and(covers) {
                return Err(covered(id));
            }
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
