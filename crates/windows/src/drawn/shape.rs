//! Where the window of a drawing is, and which parts of it there are.

use offhand_core::config::Corner;
use offhand_core::error::Error as Failed;
use offhand_core::perception::Bounds;
use offhand_core::platform::{At, Display, Drawing, Form, Label};
use windows::Win32::Foundation::{E_FAIL, HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, DeleteObject, HRGN, InvalidateRect, RGN_ERROR, RGN_OR, SetWindowRgn,
    UpdateWindow,
};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_TOPMOST, SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowPos, ShowWindow,
};
use windows::core::{Error, Result};

use super::paint::{self, Text};
use crate::display_list;

/// The gap between a corner of the display and a label there, at 100 percent.
pub(super) const GAP: u32 = 12;

/// One label as it is laid out.
pub(super) struct Line {
    pub(super) text: Text,
    pub(super) ground: [u8; 3],
    pub(super) place: Bounds,
}

/// A layer of a drawing in the pixels of the screen: rectangles of one colour,
/// and over them lines.
#[derive(Default)]
pub(super) struct Laid {
    pub(super) parts: Vec<(Bounds, [u8; 3])>,
    pub(super) lines: Vec<Line>,
}

const fn edges(place: Bounds) -> [i32; 4] {
    [
        place.x,
        place.y,
        place.x.saturating_add_unsigned(place.width),
        place.y.saturating_add_unsigned(place.height),
    ]
}

/// The smallest rectangle that holds all of `places`, as its edges.
pub(super) fn whole(places: &[Bounds]) -> Option<[i32; 4]> {
    let all = places.iter().map(|place| edges(*place));
    all.reduce(|one, other| {
        [
            one[0].min(other[0]),
            one[1].min(other[1]),
            one[2].max(other[2]),
            one[3].max(other[3]),
        ]
    })
}

/// Where a label of `size` goes on `display`.
pub(super) fn place(at: At, size: (u32, u32), display: &Display) -> Bounds {
    let (on, gap) = (display.bounds, GAP * display.scale_percent / 100);
    let (width, height) = size;
    let least = [on.x, on.y];
    let most = [
        on.x.saturating_add_unsigned(on.width.saturating_sub(width)),
        on.y.saturating_add_unsigned(on.height.saturating_sub(height)),
    ];
    let gap = gap as i32;
    let near = [least[0] + gap, least[1] + gap];
    let far = [most[0] - gap, most[1] - gap];
    let [x, y] = match at {
        At::Point(x, y) => [x, y],
        At::Corner(Corner::TopLeft) => near,
        At::Corner(Corner::TopRight) => [far[0], near[1]],
        At::Corner(Corner::BottomLeft) => [near[0], far[1]],
        At::Corner(Corner::BottomRight) => far,
    };
    Bounds {
        x: x.min(most[0]).max(least[0]),
        y: y.min(most[1]).max(least[1]),
        width,
        height,
    }
}

/// How large the label of a text is, in pixels.
type Measure<'a> = &'a dyn Fn(&Text) -> (u32, u32);

fn laid(forms: &[Form], labels: &[Label], displays: &[Display], size: Measure) -> Laid {
    let mut laid = Laid::default();
    for form in forms {
        let colour = form.colour.rgb();
        laid.parts
            .extend(form.parts.iter().map(|part| (*part, colour)));
    }
    let main = displays.iter().find(|one| one.primary);
    let main = main.or_else(|| displays.first());
    for label in labels {
        let on = match label.at {
            At::Point(x, y) => displays.iter().find(|one| one.bounds.holds(x, y)),
            At::Corner(_) => None,
        };
        let Some(display) = on.or(main) else {
            continue;
        };
        let text = Text::new(&label.text, display.scale_percent);
        laid.lines.push(Line {
            place: place(label.at, size(&text), display),
            ground: label.colour.rgb(),
            text,
        });
    }
    laid
}

/// `drawing` as it is painted, each layer over those before it: what goes by
/// itself, which an agent drew, and then what stays, which in a mode that acts
/// is what offhand itself shows.
pub(super) fn layers(drawing: &Drawing, displays: &[Display], size: Measure) -> Vec<Laid> {
    let brief = drawing.brief.as_ref();
    let under = brief.map(|brief| laid(&brief.forms, &brief.labels, displays, size));
    let over = laid(&drawing.forms, &drawing.labels, displays, size);
    under.into_iter().chain([over]).collect()
}

/// The region of `places`, seen from the point `from`.
fn region(places: &[Bounds], from: (i32, i32)) -> Result<HRGN> {
    let made = |[left, top, right, bottom]: [i32; 4]| {
        let (x, y) = from;
        // SAFETY: the call takes numbers alone.
        unsafe { CreateRectRgn(left - x, top - y, right - x, bottom - y) }
    };
    let all = made([from.0, from.1, from.0, from.1]);
    for place in places {
        let part = made(edges(*place));
        // SAFETY: both regions were made here; the second is deleted once and
        // not used again.
        unsafe {
            let joined = CombineRgn(Some(all), Some(all), Some(part), RGN_OR);
            _ = DeleteObject(part.into());
            if joined == RGN_ERROR {
                _ = DeleteObject(all.into());
                return Err(Error::from_hresult(E_FAIL));
            }
        }
    }
    Ok(all)
}

/// Shows `drawing` in `window`, in front of every other and activating none.
/// A drawing of nothing hides the window.
pub(super) fn show(window: HWND, drawing: &Drawing) -> Result<()> {
    let displays = match drawing.all_labels().next() {
        Some(_) => {
            display_list::list().map_err(|error: Failed| Error::new(E_FAIL, error.message))?
        }
        None => Vec::new(),
    };
    let layers = layers(drawing, &displays, &|text| paint::size(window, text));
    let places = layers.iter().flat_map(|laid| {
        let parts = laid.parts.iter().map(|(place, _)| *place);
        parts.chain(laid.lines.iter().map(|line| line.place))
    });
    let places: Vec<Bounds> = places.collect();
    let Some([left, top, right, bottom]) = whole(&places) else {
        // SAFETY: the window is this thread's own, and the call takes numbers.
        _ = unsafe { ShowWindow(window, SW_HIDE) };
        return Ok(());
    };
    let region = region(&places, (left, top))?;
    paint::next(layers, (left, top));
    let flags = SWP_NOACTIVATE | SWP_SHOWWINDOW;
    // SAFETY: the window is this thread's. The region is the system's once the
    // call took it, and is deleted here where it did not.
    unsafe {
        if SetWindowRgn(window, Some(region), true) == 0 {
            _ = DeleteObject(region.into());
            return Err(Error::from_thread());
        }
        let (width, height) = (right - left, bottom - top);
        SetWindowPos(window, Some(HWND_TOPMOST), left, top, width, height, flags)?;
        _ = InvalidateRect(Some(window), None::<*const RECT>, false);
        _ = UpdateWindow(window);
    }
    Ok(())
}
