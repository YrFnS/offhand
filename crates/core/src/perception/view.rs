//! Choosing which elements of a snapshot are printed: the filters and the
//! silent ones left out, then the size cap, which keeps what is on screen
//! first.

use super::element::{Bounds, Element, State};
use super::owned::Layer;
use super::role::Role;
use super::snapshot::Snapshot;
use crate::config::Limits;
use crate::error::{Error, ErrorCode};
use crate::text::fold;

/// Which elements to keep. An element is kept when every part that is set
/// holds for it; the default keeps them all.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Filter {
    /// Keep only elements with at least one capability.
    pub interactive: bool,
    /// Keep only the element with this id and everything below it.
    pub subtree: Option<u32>,
    /// Keep only elements whose name or value contains this, ignoring case.
    pub text: Option<String>,
    /// Keep only elements with this role.
    pub role: Option<Role>,
}

/// The elements of one snapshot that get printed. Each keeps the id and
/// depth it has in the snapshot, so a command can name it directly, and the
/// ids have gaps where elements were left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View<'a> {
    pub(super) elements: Vec<&'a Element>,
    /// Every element of the snapshot, printed or not.
    pub(super) all: &'a [Element],
    /// How many elements the filter kept that say something, before the
    /// cap.
    pub(super) total: usize,
    /// How many of those the cap left out are off screen. None when the cap
    /// left nothing out, or cut in tree order alone.
    pub(super) outside: Option<usize>,
    /// The most characters of a name or value to print.
    pub(super) text_chars: usize,
    /// The most characters to print of a name that is there to be read
    /// (see `name_chars`).
    pub(super) plain_text_chars: usize,
    /// The windows the snapshot's window owned (see `owned`).
    pub(super) layers: &'a [Layer],
}

impl Snapshot {
    /// The elements `filter` keeps, without those that say nothing (see
    /// `says`) unless its `role` or `subtree` asked for one, cut to
    /// `limits.snapshot_elements`: the ones on screen first (see `capped`).
    /// Fails with `invalid_args` when the filter names an id the snapshot
    /// does not have.
    pub fn view(&self, filter: &Filter, limits: &Limits) -> Result<View<'_>, Error> {
        let scope = match filter.subtree {
            Some(id) => subtree(self.elements(), id).ok_or_else(|| {
                Error::new(
                    ErrorCode::InvalidArgs,
                    format!("the snapshot has no element #{id}"),
                )
            })?,
            None => self.elements(),
        };
        let text = filter.text.as_deref().map(fold);
        let contains = |field: &str| {
            text.as_deref()
                .is_none_or(|text| fold(field).contains(text))
        };
        let elements: Vec<&Element> = scope
            .iter()
            .filter(|element| {
                says(element) || filter.role.is_some() || filter.subtree == Some(element.id)
            })
            .filter(|element| !filter.interactive || element.capabilities.any())
            .filter(|element| filter.role.is_none_or(|role| element.role == role))
            .filter(|element| {
                contains(&element.name) || element.value.as_deref().is_some_and(contains)
            })
            .collect();
        let total = elements.len();
        let asked = filter.subtree.is_some() || filter.text.is_some() || filter.role.is_some();
        let (elements, outside) = self.capped(elements, limits.snapshot_elements, asked);
        Ok(View {
            elements,
            all: self.elements(),
            total,
            outside,
            text_chars: limits.snapshot_text_chars,
            plain_text_chars: limits.snapshot_plain_text_chars,
            layers: &self.layers,
        })
    }

    /// The elements an unfiltered view prints when it may print `most`.
    pub(crate) fn printed(&self, most: usize) -> Vec<&Element> {
        let said = self.elements().iter().filter(|element| says(element));
        self.capped(said.collect(), most, false).0
    }

    /// `kept`, in tree order, cut to `most`, and how many of those left out
    /// are off screen. An element is on screen when its rectangle overlaps
    /// that of the root of its part: the window, or one the window owns.
    /// The ones on screen are kept first, and with `fill` the others then
    /// take the room left. When nothing below a root is on screen (a
    /// minimized window, a platform that gives no places) the first `most`
    /// are kept, and no count is given.
    fn capped<'a>(
        &self,
        mut kept: Vec<&'a Element>,
        most: usize,
        fill: bool,
    ) -> (Vec<&'a Element>, Option<usize>) {
        if kept.len() <= most {
            return (kept, None);
        }
        let mut root = None;
        let on_screen: Vec<u32> = self
            .elements()
            .iter()
            .filter(|element| {
                if element.depth == 0 {
                    root = element.bounds;
                }
                element
                    .bounds
                    .zip(root)
                    .is_some_and(|(at, root)| overlap(at, root))
            })
            .map(|element| element.id)
            .collect();
        // Ids are in order, so a search finds one.
        let shows = |element: &&Element| on_screen.binary_search(&element.id).is_ok();
        if !kept
            .iter()
            .any(|element| element.depth > 0 && shows(element))
        {
            kept.truncate(most);
            return (kept, None);
        }
        let (mut first, rest): (Vec<_>, Vec<_>) = kept.into_iter().partition(shows);
        first.truncate(most);
        let filled = if fill {
            rest.len().min(most - first.len())
        } else {
            0
        };
        first.extend(&rest[..filled]);
        first.sort_unstable_by_key(|element| element.id);
        (first, Some(rest.len() - filled))
    }
}

/// Whether an element's line tells more than that it is there: it is a
/// root, or it has a name, a value, a capability, or a state other than
/// being disabled.
fn says(element: &Element) -> bool {
    // A state that prints no word is the ordinary one.
    let ordinary = State {
        enabled: element.state.enabled,
        selected: element.state.selected.filter(|selected| !selected),
        ..State::default()
    };
    element.depth == 0
        || !element.name.is_empty()
        || element.value.is_some()
        || element.capabilities.any()
        || element.state != ordinary
}

/// Whether two rectangles share a point. An empty one shares none.
fn overlap(one: Bounds, other: Bounds) -> bool {
    let axis = |start: i32, size: u32, at: i32, span: u32| {
        let end = (i64::from(start) + i64::from(size)).min(i64::from(at) + i64::from(span));
        i64::from(start.max(at)) < end
    };
    axis(one.x, one.width, other.x, other.width) && axis(one.y, one.height, other.y, other.height)
}

/// The element `id` and everything below it: the run of deeper elements
/// that follows it in tree order.
fn subtree(elements: &[Element], id: u32) -> Option<&[Element]> {
    let start = elements.iter().position(|element| element.id == id)?;
    let below = elements[start + 1..]
        .iter()
        .take_while(|element| element.depth > elements[start].depth)
        .count();
    Some(&elements[start..=start + below])
}

impl<'a> View<'a> {
    /// The elements to print, in id order.
    pub fn elements(&self) -> &[&'a Element] {
        &self.elements
    }

    /// The most characters of `element`'s name to print. An element with
    /// the role `text` and no capability holds nothing but its name, which
    /// is there to be read: a paragraph, a heading, a label. It gets
    /// `limits.snapshot_plain_text_chars`; every other name is a label of
    /// something else and keeps `limits.snapshot_text_chars`, as every
    /// value does.
    pub(super) fn name_chars(&self, element: &Element) -> usize {
        if element.role == Role::Text && !element.capabilities.any() {
            self.plain_text_chars
        } else {
            self.text_chars
        }
    }

    /// How many elements the filter kept, printed or not.
    pub const fn total(&self) -> usize {
        self.total
    }

    /// The id of the last element printed when the cap dropped the rest,
    /// or 0 when it dropped all of them. None when nothing was dropped.
    pub fn cut_after(&self) -> Option<u32> {
        (self.elements.len() < self.total)
            .then(|| self.elements.last().map_or(0, |element| element.id))
    }
}
