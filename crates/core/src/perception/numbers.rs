//! The numbers of a snapshot's elements, drawn on a picture of the window.
//!
//! Each element that takes a command and has a place in the picture gets a
//! thin frame and its number beside it, in one of a few colours, so that a
//! number and its frame are told together. The number stands where it hides
//! the least of the elements around it (`Place`). It is drawn on the picture
//! as it is sent, after that was scaled down, so it can be read at any scale.

use super::element::{Bounds, Element};
use super::role::Role;
use super::screenshot::Screenshot;
use super::snapshot::Snapshot;
use super::view::Filter;
use crate::config::Limits;
use crate::error::Error;

/// The digits, five dots across and seven down, a row to a number whose
/// highest of five bits is the left dot.
const DIGITS: [[u8; 7]; 10] = [
    [
        0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
    ],
    [
        0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
    ],
    [
        0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111,
    ],
    [
        0b11111, 0b00010, 0b00100, 0b00010, 0b00001, 0b10001, 0b01110,
    ],
    [
        0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
    ],
    [
        0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
    ],
    [
        0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
    ],
    [
        0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
    ],
    [
        0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
    ],
    [
        0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
    ],
];
const ACROSS: i64 = 5;
const DOWN: i64 = 7;
/// The pixels of a dot, each way, and of the edge around the digits.
// shortcut: fixed sizes; make them a setting when a model reads them badly.
const DOT: i64 = 2;
const EDGE: i64 = 2;

type Rgb = [u8; 3];
const INK: Rgb = [255, 255, 255];
/// Dark enough each that white digits stand out on it.
const COLOURS: [Rgb; 4] = [[200, 0, 0], [0, 80, 200], [0, 115, 40], [140, 0, 160]];

/// An element's number, and its place on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Numbered {
    pub id: u32,
    pub bounds: Bounds,
}

impl Snapshot {
    /// The elements that `filter` lists, take a command and have a place, of
    /// the window itself: a picture of it does not show the windows it owns.
    pub fn numbered(&self, filter: &Filter, limits: &Limits) -> Result<Vec<Numbered>, Error> {
        let view = self.view(filter, limits)?;
        let takes = |element: &Element| {
            let window = matches!(element.role, Role::Window | Role::Dialog);
            (element.capabilities.any() || element.role == Role::MenuItem) && !window
        };
        let shown = view.elements().iter().filter(|element| takes(element));
        let own = shown.filter(|element| self.owned(element.id).is_none());
        Ok(own
            .filter_map(|element| {
                let id = element.id;
                element.bounds.map(|bounds| Numbered { id, bounds })
            })
            .collect())
    }
}

/// A rectangle of the picture's pixels, its right and its bottom left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Place {
    left: i64,
    top: i64,
    right: i64,
    bottom: i64,
}

impl Place {
    const fn at((left, top): (i64, i64), (width, height): (i64, i64)) -> Self {
        Self {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }

    const fn grown(self) -> Self {
        Self {
            left: self.left - 1,
            top: self.top - 1,
            right: self.right + 1,
            bottom: self.bottom + 1,
        }
    }

    /// The part of both, None when they do not touch.
    fn common(self, other: Self) -> Option<Self> {
        let both = Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        };
        (both.left < both.right && both.top < both.bottom).then_some(both)
    }

    /// How many pixels of `other` lie in it.
    fn hides(self, other: Self) -> i64 {
        self.common(other).map_or(0, |both| {
            (both.right - both.left) * (both.bottom - both.top)
        })
    }
}

/// `bounds` as pixels of `shot`, cut to it. None when nothing of it is there.
fn place(shot: &Screenshot, bounds: Bounds) -> Option<Place> {
    let (across, down) = shot.scale();
    let pixel = |point: i64, start: i32, scale: f64| {
        ((point - i64::from(start)) as f64 / scale).round() as i64
    };
    let x = |point: i64| pixel(point, shot.bounds.x, across);
    let y = |point: i64| pixel(point, shot.bounds.y, down);
    let (left, top) = (i64::from(bounds.x), i64::from(bounds.y));
    let whole = Place {
        left: x(left),
        top: y(top),
        right: x(left + i64::from(bounds.width)),
        bottom: y(top + i64::from(bounds.height)),
    };
    whole.common(picture(shot))
}

fn picture(shot: &Screenshot) -> Place {
    Place::at((0, 0), (shot.width.into(), shot.height.into()))
}

/// The digits of `id`, first to last.
fn digits(id: u32) -> Vec<usize> {
    let text = id.to_string();
    let digits = text.chars().filter_map(|digit| digit.to_digit(10));
    digits.map(|digit| digit as usize).collect()
}

/// Where the number of the element at `of` goes: to its left, above it, to
/// its right, below it or into its corner, the first of those that hide the
/// least of the numbers `set` so far and of the elements `around` it.
fn label(
    of: Place,
    (width, height): (i64, i64),
    around: &[Place],
    set: &[Place],
    all: Place,
) -> Place {
    let corners = [
        (of.left - width, of.top),
        (of.left, of.top - height),
        (of.right, of.top),
        (of.left, of.bottom),
        (of.left, of.top),
    ];
    let hidden = |label: Place| {
        // One that holds this element is the ground it stands on.
        let others = around.iter().filter(|other| other.common(of) != Some(of));
        let elements: i64 = others.map(|other| label.hides(*other)).sum();
        // Two that touch read as one.
        let numbers: i64 = set.iter().map(|other| label.hides(other.grown())).sum();
        elements + 16 * numbers + label.hides(of) / 2
    };
    let inside = |at: &(i64, i64)| {
        let label = Place::at(*at, (width, height));
        label.common(all) == Some(label)
    };
    let places = corners.iter().filter(|at| inside(at));
    let best = places
        .map(|at| Place::at(*at, (width, height)))
        .min_by_key(|label| hidden(*label));
    // In a picture that has room for none, what fits of it.
    best.unwrap_or_else(|| {
        let left = of.left.min(all.right - width).max(0);
        let top = of.top.min(all.bottom - height).max(0);
        Place::at((left, top), (width, height))
    })
}

impl Screenshot {
    /// The picture with the number of each of `elements` drawn on it that has
    /// a place in it, and how many those are.
    #[must_use]
    pub fn with_numbers(mut self, elements: &[Numbered]) -> (Self, usize) {
        let all = picture(&self);
        let found = |one: &Numbered| Some((one.id, place(&self, one.bounds)?));
        let places: Vec<(u32, Place)> = elements.iter().filter_map(found).collect();
        let around: Vec<Place> = places.iter().map(|(_, place)| *place).collect();
        for (id, of) in &places {
            self.frame(*of, colour(*id));
        }
        let mut set = Vec::with_capacity(places.len());
        for (id, of) in &places {
            let digits = digits(*id);
            let count = digits.len() as i64;
            let width = count * (ACROSS + 1) * DOT - DOT + 2 * EDGE;
            let size = (width, DOWN * DOT + 2 * EDGE);
            let label = label(*of, size, &around, &set, all);
            self.fill(label, colour(*id));
            for (at, digit) in (0..).zip(digits) {
                let left = label.left + EDGE + at * (ACROSS + 1) * DOT;
                self.digit(&DIGITS[digit], (left, label.top + EDGE));
            }
            set.push(label);
        }
        (self, places.len())
    }

    fn digit(&mut self, rows: &[u8; 7], (left, top): (i64, i64)) {
        for (down, row) in (0..).zip(rows) {
            for across in 0..ACROSS {
                if row >> (ACROSS - 1 - across) & 1 == 1 {
                    let dot = (left + across * DOT, top + down * DOT);
                    self.fill(Place::at(dot, (DOT, DOT)), INK);
                }
            }
        }
    }

    /// A line of one pixel along the inside of `place`.
    fn frame(&mut self, place: Place, colour: Rgb) {
        let (width, height) = (place.right - place.left, place.bottom - place.top);
        for (at, size) in [
            ((place.left, place.top), (width, 1)),
            ((place.left, place.bottom - 1), (width, 1)),
            ((place.left, place.top), (1, height)),
            ((place.right - 1, place.top), (1, height)),
        ] {
            self.fill(Place::at(at, size), colour);
        }
    }

    fn fill(&mut self, place: Place, colour: Rgb) {
        let Some(place) = place.common(picture(self)) else {
            return;
        };
        // Within the picture, so no number is below 0.
        for y in place.top..place.bottom {
            for x in place.left..place.right {
                self.put(x as u32, y as u32, colour);
            }
        }
    }
}

const fn colour(id: u32) -> Rgb {
    COLOURS[id as usize % COLOURS.len()]
}
