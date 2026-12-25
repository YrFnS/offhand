//! What the watch window shows and where it sits: the rules of `view` that
//! need no server.

use offhand_core::config::Corner;
use offhand_core::perception::Bounds;
use offhand_core::platform::Captured;

use crate::stacking::overlap;

/// The room between the watch window and the edge of the display, and
/// between two of them.
const GAP: i32 = 12;

/// A picture as the watch window shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Small {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) rgb: Vec<u8>,
}

/// `picture` with its longer side at most `side` pixels: each of its pixels
/// is the middle colour of those it stands for.
pub(crate) fn small(picture: &Captured, side: u32) -> Small {
    let (from_width, from_height) = (picture.width.max(1), picture.height.max(1));
    let longer = from_width.max(from_height);
    let side = side.clamp(1, longer);
    let to = |from: u32| {
        let to = u64::from(from) * u64::from(side) / u64::from(longer);
        u32::try_from(to).unwrap_or(from).max(1)
    };
    let (width, height) = (to(from_width), to(from_height));
    // The pixels of the picture that the pixel `at` of `all` stands for.
    let span = |at: u32, all: u32, from: u32| {
        let start = |at: u32| (u64::from(at) * u64::from(from) / u64::from(all)) as usize;
        start(at)..start(at + 1).max(start(at) + 1)
    };
    let columns: Vec<_> = (0..width).map(|x| span(x, width, from_width)).collect();
    let mut rgb = Vec::with_capacity(width as usize * height as usize * 3);
    for y in 0..height {
        let rows = span(y, height, from_height);
        for column in &columns {
            let mut sum = [0_u32; 3];
            for row in rows.clone() {
                let start = row * from_width as usize;
                let pixels = &picture.rgb[(start + column.start) * 3..(start + column.end) * 3];
                for pixel in pixels.as_chunks::<3>().0 {
                    for (sum, colour) in sum.iter_mut().zip(pixel) {
                        *sum += u32::from(*colour);
                    }
                }
            }
            let count = (rows.len() * column.len()) as u32;
            rgb.extend(sum.map(|sum| (sum / count) as u8));
        }
    }
    Small { width, height, rgb }
}

/// Where the window sits, and what that was worked out from.
#[derive(Debug, Default)]
pub(crate) struct Placing(Option<(Bounds, Asked)>);

/// The display, the size of the window and the corner it goes to.
type Asked = (Bounds, (u32, u32), Corner);

impl Placing {
    /// Whether the window has to be placed anew.
    pub(crate) fn moves(&self, display: Bounds, size: (u32, u32), corner: Corner) -> bool {
        self.0
            .is_none_or(|(_, asked)| asked != (display, size, corner))
    }

    /// Places it where none of `taken` is, and leaves it where it is while
    /// that is so.
    pub(crate) fn place(
        &mut self,
        display: Bounds,
        size: (u32, u32),
        corner: Corner,
        taken: &[Bounds],
    ) {
        let free = |place: Bounds| !taken.iter().any(|other| overlap(*other, place).is_some());
        let stays =
            |(place, asked): &(Bounds, Asked)| *asked == (display, size, corner) && free(*place);
        if self.0.as_ref().is_some_and(stays) {
            return;
        }
        let all = places(display, size, corner);
        let place = all.iter().copied().find(|place| free(*place));
        self.0 = Some((place.unwrap_or(all[0]), (display, size, corner)));
    }

    pub(crate) fn now(&self) -> Bounds {
        self.0.map_or(
            Bounds {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
            |(place, _)| place,
        )
    }
}

/// The places a window of this size has on `display`, one at least: from the
/// corner up or down, and then on in the next column.
fn places(display: Bounds, (width, height): (u32, u32), corner: Corner) -> Vec<Bounds> {
    let (right, bottom) = match corner {
        Corner::TopLeft => (false, false),
        Corner::TopRight => (true, false),
        Corner::BottomLeft => (false, true),
        Corner::BottomRight => (true, true),
    };
    let step = |size: u32| i32::try_from(size).unwrap_or(i32::MAX).saturating_add(GAP);
    let along = |start: i32, length: u32, size: u32, far: bool| {
        let length = i32::try_from(length).unwrap_or(i32::MAX);
        let count = ((length - GAP) / step(size)).max(1);
        (0..count).map(move |at| {
            let from_edge = GAP + at * step(size);
            if far {
                start + length - from_edge - (step(size) - GAP)
            } else {
                start + from_edge
            }
        })
    };
    let mut places = Vec::new();
    for x in along(display.x, display.width, width, right) {
        for y in along(display.y, display.height, height, bottom) {
            places.push(Bounds {
                x,
                y,
                width,
                height,
            });
        }
    }
    places
}
