//! The pixels of one window or one display, read from the X server with
//! `GetImage`. Nothing here posts input, moves a window or brings one to
//! the front, and no wait for the server is longer than the connection's
//! limit.
//!
//! A display is its rectangle of the root window: the screen as it shows,
//! with every window on it and without the pointer.
//!
//! A window is captured as itself or refused, but for pixels its app has
//! not drawn (below). What the server gives of one was seen in runs on Xvfb
//! 21.1.22 with openbox 3.6.1, a `gtk3-demo` window, windows of the tests'
//! own and, by hand, xcompmgr 1.1.8:
//!
//! - Nothing redirects the window (no compositing manager): the server has
//!   no picture of it, only the screen. `GetImage` on the window gave its
//!   content where it showed, black where another window was in front,
//!   which the protocol leaves undefined, and `BadMatch` for a window that
//!   was partly off the screen. So the screen is read where the window is,
//!   and only when no window is in front of it there (`stacking`), but for
//!   its own menus and tips, which are then in the picture; with another
//!   in front the answer is `unsupported`. Of a window partly off the
//!   screen, the part on it is the picture, and its rectangle says so.
//! - A compositing manager runs (a program owns the selection
//!   `_NET_WM_CM_Sn`) and the server names no pixmap of the window or of a
//!   window around it: the screen is not read, since the manager may draw
//!   over the window into its overlay window, which no listing of windows
//!   holds, and the answer is `unsupported` (`stacking`).
//! - The window is redirected (a compositing manager runs, or the window
//!   has another depth than its parent, as one in 32 bits has): the server
//!   keeps it in a pixmap, and that is read. It gave the window's own
//!   content, whole, with another window in front and partly off the
//!   screen.
//! - The window is not shown (minimised, on another workspace, unmapped by
//!   its app): `BadMatch` either way. The server keeps no picture of it,
//!   and the answer is `unsupported`.
//!
//! The look at the window, at what is in front of it and at what holds its
//! pixels, and the read of those pixels, are one step for the server: it
//! is held for this connection (`GrabServer`) from the first look to the
//! last byte of the pixels, and let go however the capture ends. No other
//! program can map, move, resize or cover a window in between, so the look
//! is not repeated after the read. With neither the hold nor such a second
//! look, a window that another program covered, moved or resized all the
//! while gave pictures with pixels of another window or of none, 19 to 278
//! of 500; with the second look and no hold, 43 to 175 of 2,000 in a
//! review. With the hold, none of 500 for each of those four
//! (`capture_race_tests`). While the server is held, every other X program
//! waits: of 200 captures on Xvfb, release build, a window of 300x200 held
//! it 0.25 ms at the fastest and 0.85 ms at the slowest, one of 1280x1024
//! 2.5 ms and 10 ms; a debug build held it 21 to 45 ms for the large one.
//! The pixels are turned into a picture after the server is let go.
//!
//! What a window's app has not drawn is not its own, and nothing here can
//! tell it from what the app drew. offhand redirects no window itself, and
//! waits for no drawing:
//!
//! - A pixmap the server has just made for a window starts as a copy of
//!   the screen where the window is. The first read after another program
//!   redirected a covered window held 12,628 pixels of the window in front,
//!   and the next, once the app had drawn again, none. A window with no
//!   background that drew once and then stopped, as a hung app does, and
//!   that was covered when redirection started, gave half of the cover's
//!   pixels in every picture, for as long as it did not draw again. A live
//!   `gtk3-demo` window did not show it in about 850 pictures.
//! - On the screen, a window with no background that is uncovered keeps
//!   what was in front of it there until its app draws again. A window of
//!   the tests' own that did not draw again gave the cover's 5,000 pixels
//!   of its 60,000 in the picture after the cover went.
//!
//! So a picture of the window of a slow or hung app can hold pixels of a
//! window that was in front of it.
//!
//! The picture is of what the app draws in, the rectangle `windows` lists
//! the window with, without the frame of the window manager. A pixel of it
//! is a screen point: X has one grid of pixels for the whole desktop, which
//! windows are placed in and input is posted in, and no scale for a
//! display. `Xft.dpi`, which `displays` reports as the scale, tells
//! toolkits how large to draw and changes no coordinate.

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Bounds;
use offhand_core::platform::Captured;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    ConnectionExt as _, Drawable, GetImageReply, ImageFormat, Visualid, Window as Id,
};

use crate::display_list;
use crate::overlay::Aside;
use crate::pixels::{self, Layout};
use crate::platform::gone;
use crate::stacking::{self, Holder, Placed, overlap};
use crate::x11::{Desktop, lost, there};

/// The window `id` as it is right now, with what holds its pixels.
/// `unsupported` when nothing does: the window is not shown, or another is
/// in front of it and the server keeps no picture of it.
fn held(desktop: &Desktop, id: Id) -> Result<(Placed, Holder), Error> {
    let window = stacking::look(desktop, id)?.ok_or_else(|| gone(id.into()))?;
    if !window.viewable {
        return Err(Error::new(
            ErrorCode::Unsupported,
            format!(
                "the window {id} is not shown, so it has no picture: it is minimised, on another \
                 workspace or hidden by its app; show it first"
            ),
        ));
    }
    Ok((window, stacking::holder(desktop, id, window)?))
}

/// The server held for this connection alone, from `hold` until this is
/// dropped: it takes no request of any other program meanwhile.
pub(crate) struct Still<'a>(&'a Desktop);

impl<'a> Still<'a> {
    pub(crate) fn hold(desktop: &'a Desktop) -> Result<Self, Error> {
        desktop.conn().grab_server().map_err(lost)?;
        Ok(Self(desktop))
    }
}

impl Drop for Still<'_> {
    fn drop(&mut self) {
        // On a connection that broke these fail, and nothing is held: the
        // server lets go when the program that holds it is gone.
        _ = self.0.conn().ungrab_server();
        _ = self.0.conn().flush();
    }
}

/// The window `id` as the server holds it, or an error that says why not.
// shortcut: pixels the app has not drawn are read as if it had. A pixmap
// the server made a moment ago, because a compositing manager just started
// or the window was just shown, holds what was on the screen there, and a
// window with no background keeps on the screen what was in front of it,
// until the app draws; a hung app does not, and its pictures then hold the
// other window's pixels for as long as it hangs. Nothing here waits for a
// drawing or knows of one; the Damage extension would tell when the app
// last drew. Seen on Xvfb with windows of the tests' own, not from a live
// app.
pub(crate) fn window(desktop: &Desktop, id: Id) -> Result<Captured, Error> {
    // Under a compositing manager the picture is the window's own, and holds
    // nothing that lies over it.
    let over = match stacking::look(desktop, id)? {
        Some(window) if !stacking::composited(desktop)? => Some(window.outer),
        Some(_) | None => None,
    };
    let _aside = over.map(|over| Aside::of(desktop, over)).transpose()?;
    let (shown, visual, image) = sent(desktop, id)?;
    picture(desktop, shown, visual, &image)
}

/// The part of the window `id` the server has pixels of, the visual they
/// are laid out by, and the pixels as it sent them. The server is held
/// from the first look at the window to the last byte of its pixels, and
/// let go however this ends.
pub(crate) fn sent(desktop: &Desktop, id: Id) -> Result<(Bounds, Visualid, GetImageReply), Error> {
    let _still = Still::hold(desktop)?;
    let (window, holder) = held(desktop, id)?;
    let sent = shown(id, window, &holder).and_then(|shown| {
        let image = ask(desktop, holder.drawable, holder.place, shown)?;
        Ok((shown, holder.visual, image))
    });
    holder.release(desktop);
    sent
}

/// The part of `window`, which `id` names, that `holder` has pixels of.
fn shown(id: Id, window: Placed, holder: &Holder) -> Result<Bounds, Error> {
    overlap(window.inner, holder.place).ok_or_else(|| {
        Error::new(
            ErrorCode::Unsupported,
            format!(
                "the window {id} is off the screen, and this desktop keeps no picture of what \
                 it does not show; move it onto the screen first"
            ),
        )
    })
}

/// The display with the number `number`, as `display_list` numbers them.
pub(crate) fn display(desktop: &Desktop, number: u32) -> Result<Captured, Error> {
    let displays = display_list::list(desktop)?;
    let Some(display) = displays.iter().find(|display| display.number == number) else {
        return Err(Error::new(
            ErrorCode::StaleRef,
            format!(
                "no display has the number {number}; this computer has {}",
                displays.len()
            ),
        ));
    };
    let outside = || {
        Error::new(
            ErrorCode::Io,
            format!("the display {number} is outside the screen of the X server"),
        )
    };
    let root = stacking::look(desktop, desktop.root)?.ok_or_else(outside)?;
    let shown = overlap(display.bounds, root.inner).ok_or_else(outside)?;
    let _aside = Aside::of(desktop, shown)?;
    let image = ask(desktop, desktop.root, root.inner, shown)?;
    picture(desktop, shown, root.visual, &image)
}

/// The whole screen as it is, with what lies over it.
pub(crate) fn screen(desktop: &Desktop) -> Result<Captured, Error> {
    let root = stacking::look(desktop, desktop.root)?.ok_or_else(|| gone(desktop.root.into()))?;
    let image = ask(desktop, desktop.root, root.inner, root.inner)?;
    picture(desktop, root.inner, root.visual, &image)
}

/// Whether the pixels of this screen can be read as colours, and whether a
/// compositing manager runs, under which a covered window has a picture
/// too. It takes none.
pub(crate) fn possible(desktop: &Desktop) -> Result<bool, Error> {
    let conn = desktop.conn();
    let mut screens = conn.setup().roots.iter();
    let screen = screens.find(|screen| screen.root == desktop.root);
    let screen = screen.expect("the connection was opened on one of the server's screens");
    Layout::of(conn.setup(), screen.root_depth, screen.root_visual)?;
    stacking::composited(desktop)
}

/// The pixels of `shown`, a part of the desktop, out of `drawable`, which
/// holds the pixels of `place`. `shown` is inside `place`. A picture
/// larger than `pixels::PIXELS_MOST` is not asked for.
fn ask(
    desktop: &Desktop,
    drawable: Drawable,
    place: Bounds,
    shown: Bounds,
) -> Result<GetImageReply, Error> {
    pixels::fits(shown.width, shown.height)?;
    let failed = || {
        Error::new(
            ErrorCode::Io,
            "the X server gave no picture: what it was asked for changed meanwhile; take it again",
        )
    };
    // A place or a size the protocol has no number for is none the server
    // has pixels for.
    let (Ok(x), Ok(y), Ok(width), Ok(height)) = (
        i16::try_from(shown.x - place.x),
        i16::try_from(shown.y - place.y),
        u16::try_from(shown.width),
        u16::try_from(shown.height),
    ) else {
        return Err(failed());
    };
    let conn = desktop.conn();
    // Whole pixels (`Z_PIXMAP`), and every bit of each.
    let asked = conn.get_image(ImageFormat::Z_PIXMAP, drawable, x, y, width, height, !0);
    let asked = asked.map_err(lost)?;
    // At most four bytes a pixel, and the head of the answer.
    let bytes = usize::from(width) * usize::from(height) * 4 + 32;
    let answer = conn.stream().with_room(bytes, || asked.reply());
    there(answer)?.ok_or_else(failed)
}

/// The picture of `shown` that `image` holds in the layout of `visual`.
fn picture(
    desktop: &Desktop,
    shown: Bounds,
    visual: Visualid,
    image: &GetImageReply,
) -> Result<Captured, Error> {
    let layout = Layout::of(desktop.conn().setup(), image.depth, visual)?;
    Ok(Captured {
        bounds: shown,
        width: shown.width,
        height: shown.height,
        rgb: layout.rgb(&image.data, shown.width, shown.height)?,
    })
}
