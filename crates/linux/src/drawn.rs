//! What offhand draws over the person's desktop (`Platform::draw`): frames,
//! signs and lines of text, each an overlay of its own (`overlay`).
//!
//! A form is one window as large as what it draws, cut to its lines (the
//! bounding shape of the Shape extension), so that what is between them shows
//! as it was. The server fills it with the colour, and keeps the picture of a
//! label as its background, so all of it stays whole with nobody to draw it
//! again, and goes with the connection that made it.
//!
//! What of a drawing goes by itself (`Brief`) is taken away by a thread that
//! waits for its time, over a connection of its own: so it goes when its time
//! is over, whatever the thread that drew it does then.

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Bounds;
use offhand_core::platform::{At, Brief, Drawing, Form, Label};
use x11rb::connection::Connection as _;
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xproto::{
    ChangeGCAux, ChangeWindowAttributesAux, ClipOrdering, ConnectionExt as _, CreateGCAux,
    Rectangle, Window as Id,
};
use x11rb::wrapper::ConnectionExt as _;

use crate::dialog_font::Face;
use crate::dialog_paint::{self, px, size};
use crate::dialog_text::{units, wrap};
use crate::display_list;
use crate::overlay::{self, Kind};
use crate::own_desktop::Placing;
use crate::pixels::Layout;
use crate::x11::{Desktop, lost};

/// The space around the text of a label.
const PAD: i32 = 6;
/// The widest the text of one is, in pixels.
const WIDEST: i32 = 1200;
const INK: [u8; 3] = [0xff, 0xff, 0xff];

/// What is drawn now, over a connection of its own.
pub(crate) struct Drawn {
    desktop: Desktop,
    layout: Layout,
    depth: u8,
    now: Vec<Id>,
    /// What was drawn before it, while the new one is made.
    before: Vec<Id>,
    /// How long a request to the server may take.
    limit: Duration,
    /// Held while a thread waits to take away what goes by itself. Dropped,
    /// it tells that thread that the drawing went first.
    brief: Option<Sender<()>>,
    /// What it was last given to draw, and when.
    last: Option<(Drawing, Instant)>,
}

/// Starts a thread that takes the windows `ids` away after `stays`, over a
/// connection of its own, unless what this gives is dropped first: then the
/// drawing they are of went before its time, and they with it.
fn goes(ids: Vec<Id>, stays: Duration, limit: Duration) -> Result<Sender<()>, Error> {
    let (held, dropped) = mpsc::channel::<()>();
    let waits = move || {
        if dropped.recv_timeout(stays) != Err(RecvTimeoutError::Timeout) {
            return;
        }
        // With no connection they stay until the next drawing, or the end.
        let Ok(desktop) = Desktop::open(limit) else {
            return;
        };
        let conn = desktop.conn();
        for id in ids {
            _ = conn.destroy_window(id);
        }
        _ = conn.sync();
    };
    let named = thread::Builder::new().name("offhand drawing".to_owned());
    match named.spawn(waits) {
        Ok(_) => Ok(held),
        Err(why) => Err(Error::new(
            ErrorCode::Io,
            format!("no thread started to take away what is drawn for a time: {why}"),
        )),
    }
}

/// The smallest rectangle that holds `parts`. None for no parts.
fn whole(parts: &[Bounds]) -> Option<Bounds> {
    let first = parts.first()?;
    let (mut left, mut top) = (first.x, first.y);
    let (mut right, mut bottom) = (first.x, first.y);
    for part in parts {
        (left, top) = (left.min(part.x), top.min(part.y));
        right = right.max(part.x.saturating_add_unsigned(part.width));
        bottom = bottom.max(part.y.saturating_add_unsigned(part.height));
    }
    Some(Bounds {
        x: left,
        y: top,
        width: right.abs_diff(left),
        height: bottom.abs_diff(top),
    })
}

impl Drawn {
    pub(crate) fn new(limit: Duration) -> Result<Self, Error> {
        let desktop = Desktop::open(limit)?;
        let setup = desktop.conn().setup();
        let mut screens = setup.roots.iter();
        let screen = screens.find(|screen| screen.root == desktop.root);
        let screen = screen.expect("the connection was opened on one of the server's screens");
        let depth = screen.root_depth;
        let layout = Layout::of(setup, depth, screen.root_visual)?;
        Ok(Self {
            desktop,
            layout,
            depth,
            now: Vec::new(),
            before: Vec::new(),
            limit,
            brief: None,
            last: None,
        })
    }

    /// Takes all of it away, which the server has done when this returns, and
    /// gives what it was last given to draw, and when.
    pub(crate) fn last(mut self) -> Option<(Drawing, Instant)> {
        let last = self.last.take();
        _ = self.draw(&Drawing::default());
        last
    }

    /// Draws `drawing` in the place of the one before, and returns once the
    /// server has it. The new one is there before the old one goes.
    pub(crate) fn draw(&mut self, drawing: &Drawing) -> Result<(), Error> {
        self.last = Some((drawing.clone(), Instant::now()));
        // The thread that waits for the one before has nothing to take away.
        self.brief = None;
        self.before = std::mem::take(&mut self.now);
        let made = self.make(drawing);
        let conn = self.desktop.conn();
        for id in self.before.drain(..) {
            conn.destroy_window(id).map_err(lost)?;
        }
        conn.sync().map_err(lost)?;
        made
    }

    fn make(&mut self, drawing: &Drawing) -> Result<(), Error> {
        // What goes by itself first: each overlay is above those before it,
        // and what stays lies over it.
        if let Some(brief) = &drawing.brief {
            let made = self.passing(brief);
            // Whatever of it was made goes after its time.
            self.brief = Some(goes(self.now.clone(), brief.stays, self.limit)?);
            made?;
        }
        for form in &drawing.forms {
            self.form(form)?;
        }
        for label in &drawing.labels {
            self.label(label)?;
        }
        Ok(())
    }

    fn passing(&mut self, brief: &Brief) -> Result<(), Error> {
        for form in &brief.forms {
            self.form(form)?;
        }
        for label in &brief.labels {
            self.label(label)?;
        }
        Ok(())
    }

    fn shows(&mut self, id: Id, place: Bounds) -> Result<(), Error> {
        self.now.push(id);
        overlay::put(&self.desktop, id, place, true)?;
        let mapped = self.desktop.conn().map_window(id);
        mapped.map(drop).map_err(lost)
    }

    fn form(&mut self, form: &Form) -> Result<(), Error> {
        let Some(place) = whole(&form.parts) else {
            return Ok(());
        };
        let colour = self.layout.pixel(form.colour.rgb());
        let id = overlay::make(&self.desktop, Kind::Drawing, place, colour)?;
        let inside = |part: &Bounds| Rectangle {
            x: px(part.x - place.x),
            y: px(part.y - place.y),
            width: u16::try_from(part.width).unwrap_or(u16::MAX),
            height: u16::try_from(part.height).unwrap_or(u16::MAX),
        };
        let parts: Vec<Rectangle> = form.parts.iter().map(inside).collect();
        let (set, kind, order) = (SO::SET, SK::BOUNDING, ClipOrdering::UNSORTED);
        let conn = self.desktop.conn();
        conn.shape_rectangles(set, kind, order, id, 0, 0, &parts)
            .map_err(lost)?;
        self.shows(id, place)
    }

    fn label(&mut self, label: &Label) -> Result<(), Error> {
        let conn = self.desktop.conn();
        let id = || conn.generate_id().map_err(lost);
        let (font, pixmap, gc) = (id()?, id()?, id()?);
        let mut face = Face::open(&self.desktop, font)?;
        // One line, whatever the text holds.
        let text = label.text.replace('\n', " ");
        // In the order it is drawn in; what is wider than any screen is cut.
        let line = units(&text, &|ch| face.covers(ch));
        let lines = wrap(line, &|unit| face.width(unit), WIDEST);
        face.make_room(&lines);
        let line = &lines[0];
        let across: i32 = line.iter().map(|unit| face.width(*unit)).sum();
        let (width, height) = (across + 2 * PAD, face.height() + 2 * PAD);
        let place = self.place(label.at, (width.unsigned_abs(), height.unsigned_abs()))?;
        let ground = self.layout.pixel(label.colour.rgb());
        let window = overlay::make(&self.desktop, Kind::Drawing, place, ground)?;
        conn.create_pixmap(self.depth, pixmap, window, size(width), size(height))
            .map_err(lost)?;
        let fill = CreateGCAux::new()
            .foreground(ground)
            .background(ground)
            .font(font);
        conn.create_gc(gc, pixmap, &fill).map_err(lost)?;
        let all = Rectangle {
            x: 0,
            y: 0,
            width: size(width),
            height: size(height),
        };
        conn.poly_fill_rectangle(pixmap, gc, &[all]).map_err(lost)?;
        let ink = ChangeGCAux::new().foreground(self.layout.pixel(INK));
        conn.change_gc(gc, &ink).map_err(lost)?;
        let pen = (PAD, PAD + face.ascent());
        dialog_paint::write(conn, (pixmap, gc), &face, line, pen);
        let shows = ChangeWindowAttributesAux::new().background_pixmap(pixmap);
        conn.change_window_attributes(window, &shows)
            .map_err(lost)?;
        conn.free_gc(gc).map_err(lost)?;
        conn.free_pixmap(pixmap).map_err(lost)?;
        conn.close_font(font).map_err(lost)?;
        self.shows(window, place)
    }

    /// Where a label of `size` goes: in a corner beside what other overlays
    /// have there, and at a point as near as it stays on its display.
    fn place(&self, at: At, size: (u32, u32)) -> Result<Bounds, Error> {
        let displays = display_list::list(&self.desktop)?;
        let main = displays.iter().find(|display| display.primary);
        let main = main.or_else(|| displays.first()).map(|one| one.bounds);
        match at {
            At::Corner(corner) => {
                let others = overlay::all(&self.desktop)?.into_iter();
                let others =
                    others.filter(|(id, _)| !self.now.contains(id) && !self.before.contains(id));
                let taken: Vec<Bounds> = others.map(|(_, place)| place).collect();
                let mut placing = Placing::default();
                placing.place(main.unwrap_or(SCREEN), size, corner, &taken);
                Ok(placing.now())
            }
            At::Point(x, y) => {
                let on = displays.iter().map(|one| one.bounds);
                let on = on.into_iter().find(|bounds| bounds.holds(x, y));
                Ok(near((x, y), size, on.or(main).unwrap_or(SCREEN)))
            }
        }
    }
}

/// What stands for a display where the server names none.
const SCREEN: Bounds = Bounds {
    x: 0,
    y: 0,
    width: 640,
    height: 480,
};

/// The place of `size` at the point, moved as far as it takes to lie on `on`.
fn near((x, y): (i32, i32), (width, height): (u32, u32), on: Bounds) -> Bounds {
    let most = |start: i32, whole: u32, part: u32| {
        start.saturating_add_unsigned(whole.saturating_sub(part))
    };
    Bounds {
        x: x.min(most(on.x, on.width, width)).max(on.x),
        y: y.min(most(on.y, on.height, height)).max(on.y),
        width,
        height,
    }
}
