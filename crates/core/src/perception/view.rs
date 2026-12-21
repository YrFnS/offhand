//! Choosing which elements of a snapshot are printed: the filters, then the
//! size cap.

use super::element::Element;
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
/// depth it has in the snapshot, so a command can name it directly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View<'a> {
    pub(super) elements: Vec<&'a Element>,
    /// How many elements the filter kept, before the cap.
    pub(super) total: usize,
    /// The most characters of a name or value to print.
    pub(super) text_chars: usize,
    /// The most characters to print of a name that is there to be read
    /// (see `name_chars`).
    pub(super) plain_text_chars: usize,
    /// The windows the snapshot's window owned (see `owned`).
    pub(super) layers: &'a [Layer],
}

impl Snapshot {
    /// The elements `filter` keeps, cut to `limits.snapshot_elements`.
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
        let mut elements: Vec<&Element> = scope
            .iter()
            .filter(|element| !filter.interactive || element.capabilities.any())
            .filter(|element| filter.role.is_none_or(|role| element.role == role))
            .filter(|element| {
                contains(&element.name) || element.value.as_deref().is_some_and(contains)
            })
            .collect();
        let total = elements.len();
        elements.truncate(limits.snapshot_elements);
        Ok(View {
            elements,
            total,
            text_chars: limits.snapshot_text_chars,
            plain_text_chars: limits.snapshot_plain_text_chars,
            layers: &self.layers,
        })
    }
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
