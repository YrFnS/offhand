//! What offhand draws over the person's desktop (`Platform::draw`): frames,
//! signs and lines of text, each an overlay of its own (`overlay`).
//!
//! A form is one window as large as what it draws, cut to its lines (the
//! bounding shape of the Shape extension), so that what is between them shows
//! as it was. The server fills it with the colour, and keeps the picture of a
//! label as its background, so all of it stays whole with nobody to draw it
//! again, and goes with the connection that made it.
//!
//! A thread of its own keeps the drawing, over a connection of its own, and
//! looks every `drawn_rules::LOOK`. So what of a drawing goes by itself
//! (`Brief`) goes when its time is over, whatever the thread that drew it does
//! then; and none of it shows while a question of any offhand does
//! (`drawn_rules`). A drawing with no such thread, or whose thread has no
//! connection, is not made; and while that thread cannot look, what goes by
//! itself is not drawn.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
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

use crate::capture::Still;
use crate::dialog_font::Face;
use crate::dialog_paint::{self, px, size};
use crate::display_list;
use crate::drawn_rules::{self, Kept, LOOK};
use crate::overlay::{self, Kind};
use crate::own_desktop::Placing;
use crate::pixels::Layout;
use crate::window_list;
use crate::x11::{Desktop, lost};

/// The space around the text of a label.
const PAD: i32 = 6;
const INK: [u8; 3] = [0xff, 0xff, 0xff];

/// What is drawn now, over a connection of its own.
pub(crate) struct Drawn {
    desktop: Desktop,
    layout: Layout,
    depth: u8,
    now: Vec<Id>,
    /// What was drawn before it, while the new one is made.
    before: Vec<Id>,
    /// How many of `now`, the first, go by themselves.
    brief: usize,
    /// Whether a question showed when it was last drawn: no window is mapped.
    asked: bool,
    /// What the thread that keeps the drawing knows of it.
    kept: Arc<Mutex<Kept>>,
    /// Dropped with the drawing, which tells that thread to end.
    _ends: Sender<()>,
    /// What it was last given to draw, and when.
    last: Option<(Drawing, Instant)>,
}

/// Whether a question shows, or one that unmapped a window of `ids` itself
/// does (`overlay::hid`), and whether any did that.
fn asked(desktop: &Desktop, ids: &[Id]) -> Result<(bool, bool), Error> {
    let (hid, shows) = overlay::hid(desktop, ids)?;
    Ok((shows || window_list::asked(desktop)?, hid))
}

/// One look of the thread that keeps a drawing: what has had its time goes,
/// and all of it is unmapped while a question shows and mapped again after,
/// where a question unmapped it and no look of this drawing saw that one too.
fn look(desktop: &Desktop, kept: &Mutex<Kept>) -> Result<(), Error> {
    // Held from before the server is asked to the end: no new drawing comes
    // in the middle of a look, with a newer answer than this one's.
    let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
    let (mut asked, hid) = self::asked(desktop, kept.all())?;
    let mut looked = kept.looks(asked, hid, Instant::now());
    let conn = desktop.conn();
    for id in &looked.gone {
        conn.destroy_window(*id).map_err(lost)?;
    }
    for id in &looked.hidden {
        conn.unmap_window(*id).map_err(lost)?;
    }
    if !looked.shown.is_empty() {
        // The server takes no request of another program while it is asked
        // once more and they are mapped: a question that opens now unmaps
        // them before that or after it, and one that did is left to the next
        // look.
        let _still = Still::hold(desktop)?;
        asked = self::asked(desktop, &looked.shown)?.0;
        if asked {
            looked.shown.clear();
        } else {
            overlay::show(desktop, &looked.shown)?;
        }
    }
    conn.sync().map_err(lost)?;
    kept.did(&looked, asked);
    Ok(())
}

/// What the thread that keeps a drawing does, until the drawing is dropped: a
/// look every `LOOK`, over `desktop`. One the server does not answer is asked
/// again at the next, over a new connection, so what has had its time stays
/// no longer than the server is away; and it is said, so that nothing more
/// that goes by itself is drawn meanwhile.
fn keeps(kept: &Mutex<Kept>, ended: &Receiver<()>, desktop: Desktop, limit: Duration) {
    let mut desktop = Some(desktop);
    while ended.recv_timeout(LOOK) == Err(RecvTimeoutError::Timeout) {
        if desktop.is_none() {
            desktop = Desktop::open(limit).ok();
        }
        let looked = desktop.as_ref().map(|open| look(open, kept));
        if !matches!(looked, Some(Ok(()))) {
            desktop = None;
            kept.lock().unwrap_or_else(PoisonError::into_inner).missed();
        }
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
        let kept = Arc::new(Mutex::new(Kept::default()));
        let (ends, ended) = mpsc::channel::<()>();
        let theirs = Arc::clone(&kept);
        let named = thread::Builder::new().name("offhand drawing".to_owned());
        let (opens, opened) = mpsc::channel();
        // With no thread to keep it, or none that reaches the server, nothing
        // is drawn: nothing would end what goes by itself, or show again what
        // a question hid.
        let started = named.spawn(move || match Desktop::open(limit) {
            Ok(open) => {
                _ = opens.send(Ok(()));
                keeps(&theirs, &ended, open, limit);
            }
            Err(why) => _ = opens.send(Err(Error::from(why))),
        });
        let no_thread = |why: &dyn std::fmt::Display| {
            let why = format!("no thread started to keep what is drawn: {why}");
            Error::new(ErrorCode::Io, why)
        };
        started.map_err(|why| no_thread(&why))?;
        opened.recv().map_err(|why| no_thread(&why))??;
        Ok(Self {
            desktop,
            layout,
            depth,
            now: Vec::new(),
            before: Vec::new(),
            brief: 0,
            asked: false,
            kept,
            _ends: ends,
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
    /// server has it. The new one is there before the old one goes. While a
    /// question shows its windows are made and not mapped: the thread that
    /// keeps the drawing maps them after.
    pub(crate) fn draw(&mut self, drawing: &Drawing) -> Result<(), Error> {
        let now = Instant::now();
        self.last = Some((drawing.clone(), now));
        // That thread waits until all of the new one is there.
        let kept = Arc::clone(&self.kept);
        let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
        self.asked = window_list::asked(&self.desktop)?;
        self.before = std::mem::take(&mut self.now);
        let stays = drawing.brief.as_ref().map(|brief| brief.stays);
        let over = stays.and_then(|stays| now.checked_add(stays));
        // With nothing to end it at that time, it is not drawn.
        let over = over.filter(|_| !kept.blind());
        let made = self.make(drawing, over.is_some());
        let conn = self.desktop.conn();
        for id in self.before.drain(..) {
            conn.destroy_window(id).map_err(lost)?;
        }
        conn.sync().map_err(lost)?;
        // Whatever of it was made is kept, and goes after its time.
        kept.takes(self.now.clone(), self.brief, over, self.asked);
        made
    }

    /// Makes the windows of `drawing`, what goes by itself only where
    /// `passing` says that its end can be waited for.
    fn make(&mut self, drawing: &Drawing, passing: bool) -> Result<(), Error> {
        self.brief = 0;
        // What goes by itself first: each overlay is above those before it,
        // and what stays lies over it.
        if let (Some(brief), true) = (&drawing.brief, passing) {
            let made = self.passing(brief);
            self.brief = self.now.len();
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
        if self.asked {
            return Ok(());
        }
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
        // One line, whatever the text holds, in the order it is drawn in.
        let covers = |ch: char| face.covers(ch);
        let line = drawn_rules::line(&label.text, &covers, &|unit| face.width(unit));
        face.make_room(std::slice::from_ref(&line));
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
        dialog_paint::write(conn, (pixmap, gc), &face, &line, pen);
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
