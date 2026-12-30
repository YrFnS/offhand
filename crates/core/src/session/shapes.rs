//! What each shape an agent draws is made of: rectangles around its place or
//! beside it, and its text.
//!
//! Every text begins with `MARK`, in the one look a platform gives a label:
//! one line of white on one of four colours. So what an agent has drawn says
//! whose it is, whatever its text holds, and nothing offhand itself shows
//! begins that way.

use crate::actions::{Shape, ShapeKind};
use crate::config::Corner;
use crate::perception::Bounds;
use crate::platform::{At, Drawing, Form, Label, frame};

/// How thick a line is, how long an arrow and how wide its head, in pixels.
const LINE: i32 = 4;
const ARROW: i32 = 72;
const HEAD: i32 = 13;
/// The room a label takes below an element, with the gap before it.
const LABEL: i32 = 44;
/// How far below each other two texts are, and how far beside each other they
/// may be without that.
const ROW: i32 = 32;
const NEAR: u32 = 400;
/// Half the side of the square that stands for a point, in pixels.
const SPOT: i32 = 12;

/// What stands before every text of an agent, which no text changes.
pub(super) const MARK: &str = "agent: ";

fn marked(text: &str) -> String {
    format!("{MARK}{text}")
}

const fn part(x: i32, y: i32, width: i32, height: i32) -> Bounds {
    Bounds {
        x,
        y,
        width: width.unsigned_abs(),
        height: height.unsigned_abs(),
    }
}

/// The area a shape is drawn at for the point `x,y` of the screen.
pub(super) const fn spot(x: i32, y: i32) -> Bounds {
    part(x - SPOT, y - SPOT, 2 * SPOT, 2 * SPOT)
}

/// The smallest area that holds both points of the screen.
pub(super) fn between((x, y): (i32, i32), (to_x, to_y): (i32, i32)) -> Bounds {
    Bounds {
        x: x.min(to_x),
        y: y.min(to_y),
        width: x.abs_diff(to_x) + 1,
        height: y.abs_diff(to_y) + 1,
    }
}

/// `at` as its left, upper, right and lower edge.
const fn edges(at: Bounds) -> [i32; 4] {
    [
        at.x,
        at.y,
        at.x.saturating_add_unsigned(at.width),
        at.y.saturating_add_unsigned(at.height),
    ]
}

/// The line of an ellipse that goes around all four corners of `at`, a row at
/// a time.
fn ellipse(at: Bounds) -> Vec<Bounds> {
    let [left, top, right, bottom] = edges(at).map(f64::from);
    let (middle, centre) = (f64::midpoint(left, right), f64::midpoint(top, bottom));
    // Half of each side times the root of two is the least that reaches the
    // corners.
    let around = |side: f64| side / 2.0 * std::f64::consts::SQRT_2 + f64::from(LINE) + 2.0;
    let (wide, high) = (around(right - left), around(bottom - top));
    let line = f64::from(LINE);
    let half = |wide: f64, high: f64, y: f64| {
        let share = 1.0 - (y / high).powi(2);
        (share > 0.0).then(|| wide * share.sqrt())
    };
    let mut parts = Vec::new();
    for row in (centre - high).floor() as i32..=(centre + high).ceil() as i32 {
        let y = f64::from(row) + 0.5 - centre;
        let Some(outer) = half(wide, high, y) else {
            continue;
        };
        let outer = (middle - outer).round() as i32..(middle + outer).round() as i32;
        match half(wide - line, high - line, y) {
            Some(inner) => {
                let inner = (middle - inner).round() as i32..(middle + inner).round() as i32;
                parts.push(part(outer.start, row, inner.start - outer.start, 1));
                parts.push(part(inner.end, row, outer.end - inner.end, 1));
            }
            None => parts.push(part(outer.start, row, outer.end - outer.start, 1)),
        }
    }
    parts.retain(|part| part.width > 0);
    parts
}

/// An arrow whose tip is just beside `at`: from its left where there is room
/// on `display`, and else from its right.
fn arrow(at: Bounds, display: Option<Bounds>) -> Vec<Bounds> {
    let [left, top, right, bottom] = edges(at);
    let y = i32::midpoint(top, bottom);
    let from_left = display.is_none_or(|display| left - ARROW - LINE >= display.x);
    // The tip, and the way from there to the tail.
    let (tip, back) = if from_left {
        (left - LINE, -1)
    } else {
        (right + LINE, 1)
    };
    let span = |near: i32, far: i32, y: i32, height: i32| {
        let (one, other) = (tip + back * near, tip + back * far);
        part(one.min(other), y, (far - near).abs(), height)
    };
    let mut parts = vec![span(HEAD, ARROW, y - LINE / 2, LINE)];
    for step in 0..HEAD {
        parts.push(span(step, step + 1, y - step / 2, step / 2 * 2 + 1));
    }
    parts
}

/// Whether a text at `there` may lie over one at `at`.
const fn near(there: At, (x, y): (i32, i32)) -> bool {
    match there {
        At::Point(left, top) => left.abs_diff(x) < NEAR && top.abs_diff(y) < ROW.unsigned_abs(),
        At::Corner(_) => false,
    }
}

/// Puts the text of `shape`, a `say`, in `corner` of the person's main
/// display, in the place of the one that was there.
pub(super) fn say(drawing: &mut Drawing, shape: &Shape, corner: Corner) {
    let said = |label: &Label| matches!(label.at, At::Corner(_));
    drawing.labels.retain(|label| !said(label));
    if let Some(text) = &shape.label {
        drawing.labels.push(Label {
            text: marked(text),
            colour: shape.colour,
            at: At::Corner(corner),
        });
    }
}

/// Adds `shape` at `at` to `drawing`. `display` is the one the place is on.
pub(super) fn add(drawing: &mut Drawing, shape: &Shape, at: Bounds, display: Option<Bounds>) {
    let [left, top, _, bottom] = edges(at);
    let parts = match shape.kind {
        ShapeKind::Circle => ellipse(at),
        ShapeKind::Box => frame(at),
        ShapeKind::Arrow => arrow(at, display),
        ShapeKind::Highlight => {
            let width = i32::try_from(at.width).unwrap_or(i32::MAX);
            vec![part(left, bottom, width, 2 * LINE)]
        }
        ShapeKind::Note => Vec::new(),
    };
    // Its text goes below all of it, or above where there is no room.
    let lowest = parts.iter().map(|part| edges(*part)[3]).max();
    let highest = parts.iter().map(|part| part.y).min();
    let (highest, lowest) = (highest.unwrap_or(top).min(top), lowest.unwrap_or(bottom));
    let lowest = lowest.max(bottom);
    if !parts.is_empty() {
        let colour = shape.colour;
        drawing.forms.push(Form { colour, parts });
    }
    if let Some(text) = &shape.label {
        let room = display.is_none_or(|display| lowest + LABEL <= edges(display)[3]);
        let (mut y, step) = if room {
            (lowest + LINE, ROW)
        } else {
            (highest - LABEL, -ROW)
        };
        // Beside the texts that are there: how wide each is only the platform
        // knows.
        while drawing.labels.iter().any(|label| near(label.at, (left, y))) {
            y += step;
        }
        drawing.labels.push(Label {
            text: marked(text),
            colour: shape.colour,
            at: At::Point(left, y),
        });
    }
}
