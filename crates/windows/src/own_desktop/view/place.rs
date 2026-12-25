//! Which windows of the agent's own desktop the watch window shows, where
//! on the person's display it sits, and where in it each of them is drawn.
//! Arithmetic only: nothing here calls the OS.

use offhand_core::config::{Corner, Watch};
use offhand_core::perception::Bounds;
use offhand_core::text::{escape, visible};

/// The watch window's title, and what its caption in the first place begins
/// with.
pub(crate) const TITLE: &str = "offhand: the agent's desktop";

/// The dots to the inch of a display at a scale of 100 percent. The two
/// lengths below are pixels on such a display, and grow with the scale.
const UNIT_DPI: u32 = 96;
/// The gap between the watch window and the edges of the display.
const MARGIN: u32 = 16;
/// The height of the line that says what the watch window is.
const CAPTION: u32 = 22;

/// One top-level window of the agent's own desktop that is not hidden, as
/// a look found it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Found {
    /// The window's handle, as a number.
    pub window: usize,
    /// The id of its process.
    pub process: u32,
    /// Whether its process is one offhand started on that desktop, or one
    /// of those started: one the desktop's job holds.
    pub held: bool,
    /// Whether it can be made the active window. An overlay, a tip and
    /// some menus are made so that they never are.
    pub active: bool,
    pub minimised: bool,
    /// The rectangle it is drawn in on that desktop, or none when it
    /// covers no pixel.
    pub bounds: Option<Bounds>,
    /// How far right of and below the corner Windows measures the window
    /// from that rectangle starts: the width of the unseen border Windows
    /// puts around a window that can be resized.
    pub inset: (i32, i32),
    /// The name of its program.
    pub app: String,
}

/// One window the watch window draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Drawn {
    /// The window's handle, as a number.
    pub window: usize,
    /// What is drawn of it, on that desktop: the part of its rectangle
    /// that is on the screen.
    pub part: Bounds,
    /// That part as the compositor is asked for it, when it is not the
    /// whole window: left, top, right, bottom from the corner Windows
    /// measures the window from, unseen border and all. Measured: a part
    /// asked for from the corner of the drawn rectangle came out two
    /// pixels to the side, the width of that border on the window tried.
    pub cut: Option<[i32; 4]>,
}

/// What the watch window shows: windows of the agent's own desktop from
/// the one at the back to the one in front, and the program of that last.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Scene {
    pub windows: Vec<Drawn>,
    pub app: Option<String>,
    /// How many programs run on that desktop, drawn or not: the processes
    /// of its job, and each other process with a window there.
    pub programs: usize,
    /// How many windows there are wholly off the screen, and so not drawn.
    pub outside: usize,
    /// The number of the watch window's place on the person's display: 0,
    /// the first, unless other servers show watch windows (see `spot`).
    pub place: u32,
}

/// The rule for which windows are shown. `found` is every window of the
/// desktop that is not hidden, from the front to the back, and `running`
/// how many processes the desktop's job holds. Shown is each window there,
/// whoever started its program, with the lists, menus and dialogs it
/// opens, unless it is minimised or covers no pixel: all of them, each in
/// its place, and not only the one a session is bound to or those of the
/// programs offhand started, so that nothing on that desktop runs unseen
/// behind another or because another program put it there. A window that
/// can never be the active one is shown only where it touches the others:
/// a menu or a tip by its window is, and the input indicator Windows draws
/// in a corner of such a desktop, in the program's own process, is not,
/// which would make the picture as large as the display and the program a
/// speck in it.
///
/// What is drawn is held to `screen`, the rectangle around the displays,
/// which that desktop shares with the person's. A program can put a window
/// anywhere, and one at 30000,30000 made the picture so large that every
/// other window in it was a dot. A window wholly off the screen is not
/// drawn and is counted, and of one partly off it the part on it is drawn.
pub(super) fn scene(found: Vec<Found>, running: usize, screen: Bounds) -> Scene {
    let mut others: Vec<u32> = found
        .iter()
        .filter(|window| !window.held)
        .map(|window| window.process)
        .collect();
    others.sort_unstable();
    others.dedup();
    let shown = found.into_iter().filter(|window| !window.minimised);
    let placed: Vec<(Found, Bounds)> = shown
        .filter_map(|window| window.bounds.map(|bounds| (window, bounds)))
        .collect();
    let all = placed.len();
    let mut shown: Vec<(Found, Drawn)> = placed
        .into_iter()
        .filter_map(|(found, whole)| {
            let part = inside(whole, screen)?;
            let left = part.x - whole.x + found.inset.0;
            let top = part.y - whole.y + found.inset.1;
            let (right, bottom) = (left + part.width as i32, top + part.height as i32);
            let cut = (part != whole).then_some([left, top, right, bottom]);
            let window = found.window;
            Some((found, Drawn { window, part, cut }))
        })
        .collect();
    let outside = all - shown.len();
    // Drawn in this order, so the one in front comes last.
    shown.reverse();
    let active = shown.iter().filter(|(window, _)| window.active);
    let active: Vec<Bounds> = active.map(|(_, drawn)| drawn.part).collect();
    let around = frame(&active);
    shown.retain(|(window, at)| window.active || around.is_some_and(|all| touch(all, at.part)));
    let front = shown.iter().rev().find(|(window, _)| window.active);
    Scene {
        app: front.map(|(window, _)| window.app.clone()),
        windows: shown.into_iter().map(|(_, drawn)| drawn).collect(),
        programs: running + others.len(),
        outside,
        place: 0,
    }
}

/// The part of `one` that is inside `other`: none when they share no pixel.
fn inside(one: Bounds, other: Bounds) -> Option<Bounds> {
    let (x, y) = (one.x.max(other.x), one.y.max(other.y));
    let right = far(one.x, one.width).min(far(other.x, other.width));
    let bottom = far(one.y, one.height).min(far(other.y, other.height));
    let width = u32::try_from(right - i64::from(x))
        .ok()
        .filter(|&width| width > 0)?;
    let height = u32::try_from(bottom - i64::from(y))
        .ok()
        .filter(|&height| height > 0)?;
    Some(Bounds {
        x,
        y,
        width,
        height,
    })
}

/// `count` of a thing, by its name for one: "1 program", "2 programs".
fn some(count: usize, thing: &str) -> String {
    let more = if count == 1 { "" } else { "s" };
    format!("{count} {thing}{more}")
}

/// The name of a program as the caption writes it: inside quotes, with
/// every character that could reorder the line or hide in it, and a quote
/// of its own, as its escape. The name is the program's to choose, and the
/// rest of the line is offhand's: written so, no name reads as offhand's
/// own words, which are never inside quotes.
fn named(app: &str) -> String {
    format!("\"{}\"", visible(app).replace('"', &escape('"')))
}

/// What the watch window says at its top, the fullest wording first: the
/// first one that fits is painted, and else the last, cut at its end.
pub(super) type Lines = [String; 3];

/// The line at the top of the watch window: what it is, and the program in
/// front of what it draws. When it draws nothing it says why: nothing is
/// open, or programs run there and none has a window to draw, with their
/// number, so that a desktop with something on it never reads as empty.
/// Windows it does not draw because they are off the screen are counted in
/// it. A watch window that is not in the first place says which it is in, as
/// "agent 2's desktop", so that the person can tell several apart. That is
/// no wider than "the agent's desktop" up to 99.
///
/// The program's name comes last, and a longer one takes the room of the
/// words before it: the second wording says less of what the window is, and
/// the third counts nothing off the screen beside a name. What is cut of the
/// third is then the end of the name, and not offhand's own first word.
pub(super) fn lines(scene: &Scene) -> Lines {
    let off = format!("{} off screen", some(scene.outside, "window"));
    let programs = some(scene.programs, "program");
    let said = match (&scene.app, scene.programs, scene.outside) {
        (Some(app), _, 0) => named(app),
        (Some(app), _, _) => format!("{off}, {}", named(app)),
        (None, 0, 0) => "nothing is open".to_owned(),
        (None, _, 0) => format!("{programs}, no window to show"),
        (None, _, _) => format!("{programs}, {off}"),
    };
    let (title, short) = match scene.place {
        0 => (TITLE.to_owned(), "offhand".to_owned()),
        place => {
            let agent = place + 1;
            (
                format!("offhand: agent {agent}'s desktop"),
                format!("offhand, agent {agent}"),
            )
        }
    };
    let least = scene.app.as_deref().map_or_else(|| said.clone(), named);
    [
        format!("{title}: {said}"),
        format!("{short}: {said}"),
        format!("{short}: {least}"),
    ]
}

/// `cut`, a part of a window counted from the window's own corner, as a
/// thumbnail counts it whose source is `source` pixels wide and high. One of
/// a window that Windows moved counted from that corner, unseen border and
/// all. A source of the size of the `frame` the window is drawn in, which
/// starts `inset` right of and below that corner, has no such border.
pub(super) fn counted(
    cut: [i32; 4],
    (frame, inset): (Bounds, (i32, i32)),
    source: (i32, i32),
) -> [i32; 4] {
    if (i64::from(source.0), i64::from(source.1))
        != (i64::from(frame.width), i64::from(frame.height))
    {
        return cut;
    }
    let [left, top, right, bottom] = cut;
    let (across, down) = inset;
    [left - across, top - down, right - across, bottom - down]
}

/// Where a side that starts at `start` and is `size` long ends.
fn far(start: i32, size: u32) -> i64 {
    i64::from(start) + i64::from(size)
}

/// Whether two rectangles share a pixel or an edge.
fn touch(one: Bounds, other: Bounds) -> bool {
    i64::from(one.x) <= far(other.x, other.width)
        && i64::from(other.x) <= far(one.x, one.width)
        && i64::from(one.y) <= far(other.y, other.height)
        && i64::from(other.y) <= far(one.y, one.height)
}

/// Where the watch window is and where it draws each window of a scene.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Layout {
    /// The watch window's rectangle on the person's display.
    pub window: Bounds,
    /// The height of the line at its top that says what it is.
    pub caption: u32,
    /// For each window of the scene, in its order, the rectangle inside
    /// the watch window it is drawn in: left, top, right, bottom.
    pub parts: Vec<(usize, [i32; 4])>,
}

/// `pixels` of a display at 100 percent, on a display with `dpi` dots to
/// the inch.
pub(super) fn scaled(pixels: u32, dpi: u32) -> u32 {
    let scaled =
        (u64::from(pixels) * u64::from(dpi) + u64::from(UNIT_DPI / 2)) / u64::from(UNIT_DPI);
    u32::try_from(scaled).unwrap_or(u32::MAX)
}

/// The smallest rectangle that holds every one of `all`: none for none.
pub(super) fn frame(all: &[Bounds]) -> Option<Bounds> {
    let left = all.iter().map(|bounds| bounds.x).min()?;
    let top = all.iter().map(|bounds| bounds.y).min()?;
    let right = all.iter().map(|b| far(b.x, b.width)).max()?;
    let bottom = all.iter().map(|b| far(b.y, b.height)).max()?;
    Some(Bounds {
        x: left,
        y: top,
        width: u32::try_from(right - i64::from(left)).unwrap_or(u32::MAX),
        height: u32::try_from(bottom - i64::from(top)).unwrap_or(u32::MAX),
    })
}

/// The most pixels a side of the watch window has on a display whose work
/// area is `work`, and the gap it keeps to the edges of that area.
pub(super) fn largest(work: Bounds, dpi: u32, watch: &Watch) -> (u32, u32) {
    let margin = scaled(MARGIN, dpi);
    let room = |length: u32| length.saturating_sub(2 * margin).max(1);
    let most = scaled(watch.side_pixels, dpi);
    (most.min(room(work.width)).min(room(work.height)), margin)
}

/// Whether `corner` is on the right, and whether it is at the bottom.
pub(super) const fn ends(corner: Corner) -> (bool, bool) {
    match corner {
        Corner::TopLeft => (false, false),
        Corner::TopRight => (true, false),
        Corner::BottomLeft => (false, true),
        Corner::BottomRight => (true, true),
    }
}

/// Lays the watch window out on a display whose work area, the part no
/// taskbar covers, is `work`, and which has `dpi` dots to the inch: in the
/// corner asked for, which is the first place (see `spot`).
///
/// The windows are drawn where they are on their own desktop, in the
/// smallest rectangle that holds them all, made smaller until it fits
/// under the caption and never larger than life. The watch window is as
/// high as that picture and its caption, and no side of it is longer than
/// `side_pixels` at the display's scale, or than the display leaves room
/// for. It is always that wide, whatever the picture's width: its caption
/// says what is and is not shown, and a narrower window cut that line off
/// ("nothing is open" did not fit in the 240 pixels it once had). With no
/// window to draw it is the caption alone.
pub(super) fn layout(windows: &[(usize, Bounds)], work: Bounds, dpi: u32, watch: &Watch) -> Layout {
    let (most, margin) = largest(work, dpi, watch);
    let caption = scaled(CAPTION, dpi).min(most);
    let all: Vec<Bounds> = windows.iter().map(|&(_, bounds)| bounds).collect();
    let frame = frame(&all);
    let scale = frame.map_or(1.0, |frame| {
        let across = f64::from(most) / f64::from(frame.width.max(1));
        let down = f64::from(most - caption) / f64::from(frame.height.max(1));
        across.min(down).min(1.0)
    });
    // Rounded, and never past the edge of the room there is: the cast
    // takes a number between 0 and `most`.
    let length = |pixels: i64| (pixels as f64 * scale).round().clamp(0.0, f64::from(most)) as u32;
    let down = frame.map_or(0, |frame| length(i64::from(frame.height)));
    let (width, height) = (most, caption + down.min(most - caption));
    // The gap to the edge, or what a display too small for it leaves.
    let place = |start: i32, length: u32, size: u32, far: bool| {
        let gap = i64::from(margin.min(length.saturating_sub(size) / 2));
        let from_start = if far {
            i64::from(length) - gap - i64::from(size)
        } else {
            gap
        };
        i32::try_from(i64::from(start) + from_start).unwrap_or(start)
    };
    let (right, bottom) = ends(watch.corner);
    let origin = frame.map_or((0, 0), |frame| (i64::from(frame.x), i64::from(frame.y)));
    let edge = |at: i64, origin: i64| length(at - origin) as i32;
    let parts = windows.iter().map(|&(window, bounds)| {
        let top = caption as i32;
        let part = [
            edge(i64::from(bounds.x), origin.0),
            top + edge(i64::from(bounds.y), origin.1),
            edge(i64::from(bounds.x) + i64::from(bounds.width), origin.0),
            top + edge(i64::from(bounds.y) + i64::from(bounds.height), origin.1),
        ];
        (window, part)
    });
    Layout {
        window: Bounds {
            x: place(work.x, work.width, width, right),
            y: place(work.y, work.height, height, bottom),
            width,
            height,
        },
        caption,
        parts: parts.collect(),
    }
}
