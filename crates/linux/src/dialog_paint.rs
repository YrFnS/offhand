//! What the question window looks like: its two buttons, and the drawing of
//! its text and frames with core requests.

use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{
    Char2b, ConnectionExt as _, CoordMode, Drawable, Gcontext, Point, Rectangle,
};
use x11rb::rust_connection::RustConnection;

use crate::dialog::Shown;
use crate::dialog_arabic::{self as arabic, ours};
use crate::dialog_font::Face;
use crate::local::Local;

pub(crate) const PAD: i32 = 12;
pub(crate) const BUTTON_HEIGHT: i32 = 32;

/// A place in a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Rect {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) width: i32,
    pub(crate) height: i32,
}

impl Rect {
    fn holds(self, x: i32, y: i32) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }
}

/// The two buttons of a window of `width` by `height`: No on the left, Yes
/// on the right.
pub(crate) fn buttons(width: i32, height: i32) -> [Rect; 2] {
    let each = (width - 3 * PAD) / 2;
    let y = height - PAD - BUTTON_HEIGHT;
    [PAD, 2 * PAD + each].map(|x| Rect {
        x,
        y,
        width: each,
        height: BUTTON_HEIGHT,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Button {
    No,
    Yes,
}

pub(crate) fn button_at(width: i32, height: i32, x: i32, y: i32) -> Option<Button> {
    let [no, yes] = buttons(width, height);
    if no.holds(x, y) {
        Some(Button::No)
    } else if yes.holds(x, y) {
        Some(Button::Yes)
    } else {
        None
    }
}

pub(crate) fn px(value: i32) -> i16 {
    i16::try_from(value).unwrap_or(i16::MAX)
}

pub(crate) fn size(value: i32) -> u16 {
    u16::try_from(value.max(1)).unwrap_or(u16::MAX)
}

/// The dark pixels of `unit`, one of `ours`, with the pen at `x` on the
/// base line `y`.
fn dots(unit: u16, x: i32, y: i32) -> Vec<Point> {
    let mut dots = Vec::new();
    for (row, down) in arabic::rows(unit).into_iter().flatten().zip(0..) {
        for across in (0..arabic::WIDTH).filter(|across| row << across & 0x8000 != 0) {
            dots.push(Point {
                x: px(x + across),
                y: px(y - arabic::ASCENT + down),
            });
        }
    }
    dots
}

/// Draws `line` on the window or pixmap `on`, with the pen at `at` on the base
/// line.
pub(crate) fn write(
    conn: &RustConnection<Local>,
    (on, gc): (Drawable, Gcontext),
    face: &Face,
    line: &[u16],
    at: (i32, i32),
) {
    let (mut x, y) = at;
    for run in line.chunk_by(|a, b| ours(*a) == ours(*b)) {
        if ours(run[0]) {
            for (at, unit) in run.iter().enumerate() {
                // A mark goes on the letter that follows it here, past
                // the mark that is on it already.
                let marks = run[at..].iter().take_while(|unit| face.width(**unit) == 0);
                let mut marks: Vec<u16> = marks.copied().collect();
                marks.reverse();
                let letter = run.get(at + marks.len());
                let right = letter.and_then(|letter| arabic::place(*letter, &marks));
                let dots = dots(*unit, x + right.unwrap_or(0), y);
                _ = conn.poly_point(CoordMode::ORIGIN, on, gc, &dots);
                x += face.width(*unit);
            }
            continue;
        }
        for chunk in run.chunks(200) {
            let text: Vec<Char2b> = chunk
                .iter()
                .map(|unit| Char2b {
                    byte1: (unit >> 8) as u8,
                    byte2: *unit as u8,
                })
                .collect();
            _ = conn.image_text16(on, gc, px(x), px(y), &text);
            x += chunk.iter().map(|unit| face.width(*unit)).sum::<i32>();
        }
    }
}

/// Draws the whole window.
pub(crate) fn paint(
    shown: &Shown,
    face: &Face,
    lines: &[Vec<u16>],
    (width, height): (i32, i32),
    pressed: Option<Button>,
) {
    let conn = shown.own.conn();
    let (window, gc) = (shown.window, shown.gc);
    let whole = Rectangle {
        x: 0,
        y: 0,
        width: size(width),
        height: size(height),
    };
    let rect = |one: Rect| Rectangle {
        x: px(one.x),
        y: px(one.y),
        width: size(one.width),
        height: size(one.height),
    };
    _ = conn.clear_area(false, window, 0, 0, 0, 0);
    _ = conn.poly_rectangle(window, gc, &[whole]);
    let mut y = PAD + face.ascent();
    for line in lines {
        write(conn, (window, gc), face, line, (PAD, y));
        y += face.height();
    }
    let [no, yes] = buttons(width, height);
    for (one, label, button) in [(no, "No", Button::No), (yes, "Yes", Button::Yes)] {
        _ = conn.poly_rectangle(window, gc, &[rect(one)]);
        if label == "No" || pressed == Some(button) {
            // No is the default: a second frame. A pressed one is framed too.
            let inner = Rect {
                x: one.x + 2,
                y: one.y + 2,
                width: one.width - 4,
                height: one.height - 4,
            };
            _ = conn.poly_rectangle(window, gc, &[rect(inner)]);
        }
        let text: Vec<Char2b> = label
            .bytes()
            .map(|byte| Char2b {
                byte1: 0,
                byte2: byte,
            })
            .collect();
        let across: i32 = label.bytes().map(|byte| face.width(byte.into())).sum();
        let at = (
            one.x + (one.width - across) / 2,
            one.y + (one.height + face.ascent() - face.descent()) / 2,
        );
        _ = conn.image_text16(window, gc, px(at.0), px(at.1), &text);
    }
    _ = conn.flush();
}
