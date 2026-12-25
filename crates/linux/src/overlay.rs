//! A window of offhand's own that lies over the person's desktop and takes
//! nothing from it.
//!
//! No window manager manages it (override-redirect), so it is never given the
//! keyboard, is on no taskbar and in no list of windows. Its input shape is
//! empty (the Shape extension), so each click and each move of the pointer
//! goes to what is under it. So `point_shows` passes it over: what a click at
//! a point goes to is the window below.
//!
//! It carries a mark (`MARK`), by which any offhand knows it. X has no way to
//! keep a window out of a picture of the screen, so a picture that it would be
//! in is taken without it: it is unmapped, what is under it is given a moment
//! to draw itself again, and it is mapped again after (`Aside`). A picture the
//! server keeps of one window alone needs none of that.

use std::thread::sleep;
use std::time::Duration;

use offhand_core::error::Error;
use offhand_core::perception::Bounds;
use x11rb::connection::Connection as _;
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xproto::{
    AtomEnum, ClipOrdering, ConfigureWindowAux, ConnectionExt as _, CreateWindowAux, PropMode,
    StackMode, Window as Id, WindowClass,
};
use x11rb::wrapper::ConnectionExt as _;

use crate::process;
use crate::stacking::{self, overlap};
use crate::window_list;
use crate::x11::{Desktop, lost, there};

/// The property of such a window, which holds what it is for.
const MARK: &str = "_OFFHAND_OVER";

/// How long an app has to draw what an overlay lay over, once that is gone.
/// The server tells the app at once; one that is busy for longer leaves the
/// place as it was filled last, which is with its background or not at all.
const DRAWS: Duration = Duration::from_millis(100);

/// The longest one may be missing for a picture. One that is missing for
/// longer was hidden by something else, and is put back by who made it.
pub(crate) const MISSED: Duration = Duration::from_secs(2);

/// What an overlay is for, as its mark says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// The view of an agent's own desktop.
    View = 1,
    /// A part of what `drawn` draws for the person.
    Drawing = 2,
}

/// Makes one at `place`, in the colour `background`, not mapped yet. It goes
/// with the connection of `desktop`.
pub(crate) fn make(
    desktop: &Desktop,
    kind: Kind,
    place: Bounds,
    background: u32,
) -> Result<Id, Error> {
    let conn = desktop.conn();
    let id = conn.generate_id().map_err(lost)?;
    let look = CreateWindowAux::new()
        .override_redirect(1)
        .background_pixel(background);
    let class = WindowClass::INPUT_OUTPUT;
    let (x, y, width, height) = shorts(place);
    let made = conn.create_window(0, id, desktop.root, x, y, width, height, 0, class, 0, &look);
    made.map_err(lost)?.check().map_err(lost)?;
    // No rectangle: no point of it takes the pointer. A server that does not
    // know the extension gets no overlay, which would swallow clicks there.
    let through = conn.shape_rectangles(SO::SET, SK::INPUT, ClipOrdering::UNSORTED, id, 0, 0, &[]);
    through.map_err(lost)?.check().map_err(lost)?;
    let mark = conn.intern_atom(false, MARK.as_bytes()).map_err(lost)?;
    let mark = mark.reply().map_err(lost)?.atom;
    let number = AtomEnum::CARDINAL;
    let replace = PropMode::REPLACE;
    conn.change_property32(replace, id, mark, number, &[kind as u32])
        .map_err(lost)?;
    let own = [std::process::id()];
    conn.change_property32(replace, id, desktop.atoms._NET_WM_PID, number, &own)
        .map_err(lost)?;
    conn.flush().map_err(lost)?;
    Ok(id)
}

fn shorts(place: Bounds) -> (i16, i16, u16, u16) {
    let at = |at: i32| i16::try_from(at).unwrap_or_default();
    let size = |size: u32| u16::try_from(size.max(1)).unwrap_or(u16::MAX);
    (
        at(place.x),
        at(place.y),
        size(place.width),
        size(place.height),
    )
}

/// Puts the overlay `id` at `place`, above every window there is now where
/// `above` says so.
pub(crate) fn put(desktop: &Desktop, id: Id, place: Bounds, above: bool) -> Result<(), Error> {
    let mut to = ConfigureWindowAux::new()
        .x(place.x)
        .y(place.y)
        .width(place.width.max(1))
        .height(place.height.max(1));
    if above {
        to = to.stack_mode(StackMode::ABOVE);
    }
    let sent = desktop.conn().configure_window(id, &to);
    sent.map(drop).map_err(lost)
}

/// Whether `id` is an overlay of an offhand, this one or another: it carries
/// the mark, takes no point, and is made by a program of this one's name.
pub(crate) fn is_one(desktop: &Desktop, id: Id) -> Result<bool, Error> {
    let conn = desktop.conn();
    let asked = conn.intern_atom(true, MARK.as_bytes()).map_err(lost)?;
    let mark = asked.reply().map_err(lost)?.atom;
    if mark == x11rb::NONE {
        return Ok(false);
    }
    let marked = desktop.property(id, mark, 1)?;
    if marked.is_none_or(|read| read.type_ == x11rb::NONE) {
        return Ok(false);
    }
    let through = conn.shape_get_rectangles(id, SK::INPUT).map_err(lost)?;
    let Some(through) = there(through.reply())? else {
        return Ok(false);
    };
    let Some((_, maker)) = window_list::read(desktop, id)? else {
        return Ok(false);
    };
    let own = process::read(std::process::id()).1;
    let made = maker.pid.map(|pid| process::read(pid).1);
    Ok(through.rectangles.is_empty() && !own.is_empty() && made == Some(own))
}

/// The overlays that are mapped now, each with its place.
pub(crate) fn all(desktop: &Desktop) -> Result<Vec<(Id, Bounds)>, Error> {
    let conn = desktop.conn();
    let tree = conn.query_tree(desktop.root).map_err(lost)?;
    let mut found = Vec::new();
    for id in tree.reply().map_err(lost)?.children {
        let kind = conn.get_window_attributes(id).map_err(lost)?;
        let loose = there(kind.reply())?.is_some_and(|kind| kind.override_redirect);
        if loose
            && is_one(desktop, id)?
            && let Some(placed) = stacking::look(desktop, id)?
            && placed.viewable
        {
            found.push((id, placed.outer));
        }
    }
    Ok(found)
}

/// Overlays that are out of the way of a picture until this is dropped.
pub(crate) struct Aside<'a> {
    desktop: &'a Desktop,
    away: Vec<Id>,
}

impl<'a> Aside<'a> {
    /// Unmaps those that lie over `area`, and waits until what is under them
    /// had its time to draw itself. It waits for nothing where there is none.
    pub(crate) fn of(desktop: &'a Desktop, area: Bounds) -> Result<Self, Error> {
        let mut aside = Self {
            desktop,
            away: Vec::new(),
        };
        for (id, place) in all(desktop)? {
            if overlap(place, area).is_some() {
                desktop.conn().unmap_window(id).map_err(lost)?;
                aside.away.push(id);
            }
        }
        if !aside.away.is_empty() {
            desktop.conn().sync().map_err(lost)?;
            sleep(DRAWS);
        }
        Ok(aside)
    }
}

impl Drop for Aside<'_> {
    fn drop(&mut self) {
        for id in &self.away {
            // One that is gone by now, or a server that is, has none to show.
            _ = self.desktop.conn().map_window(*id);
        }
        _ = self.desktop.conn().flush();
    }
}
