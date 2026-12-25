//! How much of a name and of a value a snapshot prints. `whole` is the way
//! to what is cut here.

use super::element::Element;
use super::role::Role;
use crate::config::Limits;
use crate::text::shorten;

/// What stands between two columns of a row of a list, whose value they are
/// where the platform says what they hold.
pub const BETWEEN_COLUMNS: &str = " | ";

/// The most characters to print of a name or a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Most {
    /// Of one that is a label or the content of a field.
    label: usize,
    /// Of one that is there to be read.
    plain: usize,
}

impl Most {
    /// Cuts nothing.
    pub const WHOLE: Self = Self::same(usize::MAX);

    /// `chars` of every one.
    pub const fn same(chars: usize) -> Self {
        Self {
            label: chars,
            plain: chars,
        }
    }

    pub const fn of(limits: &Limits) -> Self {
        Self {
            label: limits.snapshot_text_chars,
            plain: limits.snapshot_plain_text_chars,
        }
    }

    /// The name of `element` as printed. An element with the role `text`
    /// or `heading` and no capability holds nothing but its name, which is there to be
    /// read: a paragraph, a title, a label. It gets
    /// `limits.snapshot_plain_text_chars`; every other name is a label of
    /// something else and keeps `limits.snapshot_text_chars`.
    pub fn name(self, element: &Element) -> String {
        let read = element.role.is_read() && !element.capabilities.any();
        shorten(&element.name, if read { self.plain } else { self.label })
    }

    /// What a cell of a table shows, which is there to be read.
    pub fn of_cell(self, text: &str) -> String {
        shorten(text, self.plain)
    }

    /// The value of `element` as printed: cut to
    /// `limits.snapshot_text_chars`, but that of a row nobody can set is
    /// its columns, there to be read as a text is, and gets
    /// `limits.snapshot_plain_text_chars` for them all.
    pub fn value(self, element: &Element) -> Option<String> {
        let value = element.value.as_deref()?;
        let row = element.role == Role::ListItem && !element.capabilities.set_value;
        Some(if row {
            columns(value, self.plain)
        } else {
            shorten(value, self.label)
        })
    }
}

/// `row` cut to `most` characters, the longest of its columns first: a
/// short one is told however long the one before it is. One of so many
/// columns that no part of each has room is cut at its end.
fn columns(row: &str, most: usize) -> String {
    let columns: Vec<&str> = row.split(BETWEEN_COLUMNS).collect();
    let between = BETWEEN_COLUMNS.len() * (columns.len() - 1);
    if row.chars().count() <= most || between >= most {
        return shorten(row, most);
    }
    let lengths: Vec<usize> = columns.iter().map(|text| text.chars().count()).collect();
    // What one column may take, with the mark of a cut one.
    let fits = |each: &usize| {
        let taken = lengths.iter().map(|length| length.min(each));
        taken.sum::<usize>() <= most - between
    };
    let Some(each) = (1..=most).rev().find(fits) else {
        return shorten(row, most);
    };
    let cut = columns.iter().zip(lengths).map(|(text, length)| {
        let kept = if length > each { each - 1 } else { length };
        shorten(text, kept)
    });
    cut.collect::<Vec<_>>().join(BETWEEN_COLUMNS)
}
