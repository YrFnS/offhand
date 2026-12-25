//! The watch window: a small window on the person's desktop that shows the
//! agent's own, so that what a session does there is not done unseen.
//!
//! It is an overlay (`overlay`): it never has the keyboard, every click goes
//! through it to what is under it, and it is in no list and no picture that
//! offhand gives. The person moves it with `watch.corner` and sizes it with
//! `watch.side_pixels` in the config file, which each look goes by
//! (`WatchNow`), and `watch.show` or `--no-watch` leaves it out of the next
//! run.
//!
//! A thread makes and serves it, over a connection of its own to each of the
//! two X servers. Every `watch.refresh_millis` it takes the screen of the
//! agent's desktop, makes it smaller, and draws it where it is another than
//! the one before. The server keeps what was drawn as the window's
//! background, so it stays whole when something that lay over it goes.
//!
//! Nothing takes it away for long: a look finds it hidden or covered and puts
//! it back (`overlay::MISSED` says how soon, since a picture hides it for a
//! moment). So whether the person is shown the desktop is never remembered:
//! `View::shown` asks the server each time.

use std::cell::Cell;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use offhand_core::config::{Watch, WatchNow};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Bounds;
use offhand_core::platform::Display;
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{
    ChangeWindowAttributesAux, ConnectionExt as _, CreateGCAux, ImageFormat, Rectangle,
    Window as Id,
};

use super::place::{Placing, small};
use crate::overlay::{self, Kind, MISSED};
use crate::pixels::Layout;
use crate::stacking::{self, overlap};
use crate::x11::{Desktop, lost};
use crate::{capture, display_list};

/// What the line at the top says. Core fonts have these letters.
const TITLE: &str = "offhand: the agent's desktop";
/// The height of that line, and where its text stands in it.
pub(super) const LINE: u32 = 18;
const TEXT: (i16, i16) = (6, 13);
/// The colours of the line: its ground and its text, as red, green and blue.
const GROUND: [u8; 3] = [0x20, 0x24, 0x2c];
const INK: [u8; 3] = [0xff, 0xff, 0xff];
/// The most bytes of pixels one request holds: a request of any server may
/// be 256 KiB long.
const STRIP: usize = 200 * 1024;
/// How many looks apart the other watch windows are looked for.
const OTHERS: u32 = 8;

/// The watch window of one desktop. Dropping it takes the window away.
pub(crate) struct View {
    stop: Option<Sender<()>>,
    serves: Option<JoinHandle<()>>,
    id: Id,
    /// A connection to the person's server, to ask about the window.
    persons: Desktop,
    /// When it was last seen on the screen.
    seen: Cell<Instant>,
}

impl Drop for View {
    fn drop(&mut self) {
        self.stop = None;
        if let Some(serves) = self.serves.take() {
            _ = serves.join();
        }
    }
}

impl View {
    /// Shows the screen of `own` as `watch` says, on the display the
    /// environment names, and returns once it is there to be seen. No wait
    /// for either server is longer than `limit`.
    pub(crate) fn start(own: Desktop, watch: &Watch, limit: Duration) -> Result<Self, Error> {
        let persons = Desktop::open(limit)?;
        let theirs = Desktop::open(limit)?;
        let watch = WatchNow::new(watch.clone());
        let (ready, told) = mpsc::channel();
        let (stop, stopped) = mpsc::channel();
        let serves = move || {
            let first = Window::make(theirs, own, watch).and_then(|mut window| {
                window.look()?;
                Ok(window)
            });
            match first {
                Ok(window) => {
                    if ready.send(Ok(window.id)).is_ok() {
                        window.runs(&stopped);
                    }
                }
                Err(error) => _ = ready.send(Err(error)),
            }
        };
        let failed = |error: std::io::Error| {
            Error::new(
                ErrorCode::Io,
                format!("the watch window has no thread: {error}"),
            )
        };
        let serves = thread::Builder::new()
            .name("offhand watch window".to_owned())
            .spawn(serves)
            .map_err(failed)?;
        // The thread ends by itself, and is not waited for where it hangs.
        let id = told.recv_timeout(limit * 4).map_err(|_| {
            Error::new(
                ErrorCode::Io,
                "the watch window was not there in time, so it was left out",
            )
        })??;
        Ok(Self {
            stop: Some(stop),
            serves: Some(serves),
            id,
            persons,
            seen: Cell::new(Instant::now()),
        })
    }

    /// Whether the window is on a display now. One that a picture took aside
    /// a moment ago still counts.
    pub(crate) fn shown(&self) -> bool {
        if self.serves.as_ref().is_none_or(JoinHandle::is_finished) {
            return false;
        }
        let Ok(Some(placed)) = stacking::look(&self.persons, self.id) else {
            return false;
        };
        let displays = display_list::list(&self.persons).unwrap_or_default();
        let on = |display: &Display| overlap(display.bounds, placed.outer).is_some();
        if !displays.iter().any(on) {
            return false;
        }
        if placed.viewable {
            self.seen.set(Instant::now());
        }
        self.seen.get().elapsed() < MISSED
    }
}

/// The window, as the thread that serves it has it.
struct Window {
    theirs: Desktop,
    own: Desktop,
    watch: WatchNow,
    id: Id,
    layout: Layout,
    /// What the last look drew, and where.
    drawn: Option<(Bounds, Vec<u8>)>,
    placing: Placing,
    looks: u32,
    /// Since when the window is not mapped, where it is not.
    missing: Option<Instant>,
}

impl Window {
    fn make(theirs: Desktop, own: Desktop, watch: WatchNow) -> Result<Self, Error> {
        let setup = theirs.conn().setup();
        let mut screens = setup.roots.iter();
        let screen = screens.find(|screen| screen.root == theirs.root);
        let screen = screen.expect("the connection was opened on one of the server's screens");
        let layout = Layout::of(setup, screen.root_depth, screen.root_visual)?;
        let place = Bounds {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        };
        let id = overlay::make(&theirs, Kind::View, place, layout.pixel(GROUND))?;
        Ok(Self {
            theirs,
            own,
            watch,
            id,
            layout,
            drawn: None,
            placing: Placing::default(),
            looks: 0,
            missing: None,
        })
    }

    /// Looks until `stop` is closed, or one of the two servers is gone.
    fn runs(mut self, stop: &Receiver<()>) {
        let every = Duration::from_millis(self.watch.now().refresh_millis.into());
        while stop.recv_timeout(every) == Err(RecvTimeoutError::Timeout) {
            if self.look().is_err() {
                return;
            }
        }
    }

    /// Draws what the agent's desktop shows now, where the window belongs.
    fn look(&mut self) -> Result<(), Error> {
        self.watch.look();
        let displays = display_list::list(&self.theirs)?;
        let display = displays.iter().find(|display| display.primary);
        let Some(display) = display.or_else(|| displays.first()) else {
            return Err(Error::new(
                ErrorCode::Unsupported,
                "no display is on that could show the watch window",
            ));
        };
        let watch = self.watch.now();
        let screen = capture::screen(&self.own)?;
        let side = watch.side_pixels * display.scale_percent / 100;
        let picture = small(&screen, side.min(display.bounds.width));
        let size = (picture.width, picture.height + LINE);
        if self.looks.is_multiple_of(OTHERS)
            || self.placing.moves(display.bounds, size, watch.corner)
        {
            let first = self.drawn.is_none();
            let all = overlay::all(&self.theirs)?.into_iter();
            // Of two that came to one place at once, the later one moves.
            let others = all.filter(|(other, _)| *other != self.id && (first || *other < self.id));
            let taken: Vec<Bounds> = others.map(|(_, place)| place).collect();
            self.placing
                .place(display.bounds, size, watch.corner, &taken);
        }
        self.looks = self.looks.wrapping_add(1);
        let place = self.placing.now();
        let above = watch.on_top || self.drawn.is_none();
        overlay::put(&self.theirs, self.id, place, above)?;
        let same = self.drawn.as_ref();
        if same.is_none_or(|(at, rgb)| (at.width, *rgb != picture.rgb) != (place.width, false)) {
            self.draw(size, &picture.rgb)?;
            self.drawn = Some((place, picture.rgb));
        }
        self.show()
    }

    /// Maps the window, where nothing took it aside a moment ago.
    fn show(&mut self) -> Result<(), Error> {
        let gone = || Error::new(ErrorCode::Io, "the watch window is gone");
        let now = stacking::look(&self.theirs, self.id)?.ok_or_else(gone)?;
        if now.viewable {
            self.missing = None;
            return Ok(());
        }
        let first = self.looks == 1;
        let since = *self.missing.get_or_insert_with(Instant::now);
        if first || since.elapsed() >= MISSED {
            self.theirs.conn().map_window(self.id).map_err(lost)?;
            self.theirs.conn().flush().map_err(lost)?;
        }
        Ok(())
    }

    /// Draws the line and `rgb` below it as the window's background.
    fn draw(&self, (width, height): (u32, u32), rgb: &[u8]) -> Result<(), Error> {
        let conn = self.theirs.conn();
        let short = |number: u32| u16::try_from(number).unwrap_or(u16::MAX);
        let (pixmap, gc) = (
            conn.generate_id().map_err(lost)?,
            conn.generate_id().map_err(lost)?,
        );
        let screens = &conn.setup().roots;
        let screen = screens
            .iter()
            .find(|screen| screen.root == self.theirs.root);
        let depth = screen.map_or(24, |screen| screen.root_depth);
        conn.create_pixmap(depth, pixmap, self.id, short(width), short(height))
            .map_err(lost)?;
        let ground = CreateGCAux::new().foreground(self.layout.pixel(GROUND));
        conn.create_gc(gc, pixmap, &ground).map_err(lost)?;
        let line = Rectangle {
            x: 0,
            y: 0,
            width: short(width),
            height: short(LINE),
        };
        conn.poly_fill_rectangle(pixmap, gc, &[line])
            .map_err(lost)?;
        self.write(pixmap)?;
        let row = self.layout.row(width);
        let rows = (STRIP / row.max(1)).max(1);
        let mut y = LINE;
        for strip in rgb.chunks(rows * width as usize * 3) {
            let count = short((strip.len() / (width as usize * 3)) as u32);
            let image = self.layout.image(strip, width);
            let at = i16::try_from(y).unwrap_or(i16::MAX);
            conn.put_image(
                ImageFormat::Z_PIXMAP,
                pixmap,
                gc,
                short(width),
                count,
                0,
                at,
                0,
                depth,
                &image,
            )
            .map_err(lost)?;
            y += u32::from(count);
        }
        let shows = ChangeWindowAttributesAux::new().background_pixmap(pixmap);
        conn.change_window_attributes(self.id, &shows)
            .map_err(lost)?;
        conn.clear_area(false, self.id, 0, 0, 0, 0).map_err(lost)?;
        conn.free_gc(gc).map_err(lost)?;
        // The server keeps it for as long as it is the window's background.
        conn.free_pixmap(pixmap).map_err(lost)?;
        conn.flush().map_err(lost)
    }

    /// Writes the title on `pixmap`. A server without core fonts leaves the
    /// line empty.
    fn write(&self, pixmap: u32) -> Result<(), Error> {
        let conn = self.theirs.conn();
        let (font, gc) = (
            conn.generate_id().map_err(lost)?,
            conn.generate_id().map_err(lost)?,
        );
        if conn
            .open_font(font, b"fixed")
            .map_err(lost)?
            .check()
            .is_err()
        {
            return Ok(());
        }
        let ink = CreateGCAux::new()
            .foreground(self.layout.pixel(INK))
            .background(self.layout.pixel(GROUND))
            .font(font);
        conn.create_gc(gc, pixmap, &ink).map_err(lost)?;
        conn.image_text8(pixmap, gc, TEXT.0, TEXT.1, TITLE.as_bytes())
            .map_err(lost)?;
        conn.free_gc(gc).map_err(lost)?;
        conn.close_font(font).map(drop).map_err(lost)
    }
}
