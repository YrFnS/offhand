//! What is open in front of a window: its menus, dialogs and popovers, by
//! name and by the numbers of their elements, so that a caller finds one
//! without reading the window.
//!
//! 1. Each window that the window owns (`owned`): a menu, a dialog, a list
//!    that a field dropped down.
//! 2. What an app draws inside its window as if it were one, as a web page
//!    does: an element that says it is a dialog or a window, and a menu whose
//!    items stand one below the other. A menu bar has them side by side. Only
//!    one that has a place in the window counts, since an app may list what it
//!    has closed too.

use serde_json::{Value, json};

use super::element::{Bounds, Element};
use super::role::Role;
use super::snapshot::Snapshot;
use super::view::subtree;
use crate::text::quote;

/// One menu, dialog or popover that is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Surface<'a> {
    /// `menu`, `dialog`, or the role of what else it is.
    pub kind: &'static str,
    pub name: &'a str,
    /// The numbers of its first and of its last element.
    pub first: u32,
    pub last: u32,
}

impl Surface<'_> {
    pub(super) fn holds(&self, id: u32) -> bool {
        (self.first..=self.last).contains(&id)
    }
}

/// `menu "File" #1-#14`, for each of `surfaces`, with at most `chars`
/// characters of a name, and None where nothing is open.
pub fn named(surfaces: &[Surface<'_>], chars: usize) -> Option<String> {
    let one = |surface: &Surface<'_>| {
        let name = match surface.name.trim() {
            "" => String::new(),
            name => format!(" {}", quote(name, chars)),
        };
        let (first, last) = (surface.first, surface.last);
        let last = if last > first {
            format!("-#{last}")
        } else {
            String::new()
        };
        format!("{}{name} #{first}{last}", surface.kind)
    };
    let all: Vec<String> = surfaces.iter().map(one).collect();
    (!all.is_empty()).then(|| all.join(", "))
}

/// The same for the JSON form.
pub fn as_json(surfaces: &[Surface<'_>], chars: usize) -> Value {
    let one = |surface: &Surface<'_>| {
        json!({
            "kind": surface.kind,
            "name": crate::text::shorten(surface.name, chars),
            "first": surface.first,
            "last": surface.last,
        })
    };
    surfaces.iter().map(one).collect()
}

/// Whether both rectangles have a point in common.
fn meet(one: Bounds, other: Bounds) -> bool {
    let along = |a: i32, a_long: u32, b: i32, b_long: u32| {
        let (a, b) = (i64::from(a), i64::from(b));
        a.max(b) < (a + i64::from(a_long)).min(b + i64::from(b_long))
    };
    along(one.x, one.width, other.x, other.width) && along(one.y, one.height, other.y, other.height)
}

/// Whether the items of the menu `menu`, whose element comes first in it,
/// stand one below the other.
fn is_dropped_down(menu: &[Element]) -> bool {
    let items = menu.iter().filter(|item| item.role == Role::MenuItem);
    let mut places = items.filter_map(|item| item.bounds);
    let (Some(first), Some(second)) = (places.next(), places.next()) else {
        return false;
    };
    i64::from(second.y) >= i64::from(first.y) + i64::from(first.height) && first.height > 0
}

impl Snapshot {
    /// What is open in front of the window, the frontmost first: the windows
    /// it owns, then what it draws itself.
    pub fn surfaces(&self) -> Vec<Surface<'_>> {
        let mut found = self.owned_surfaces();
        let owned = found.last().map_or(0, |last| last.last);
        let own = usize::try_from(owned).unwrap_or(usize::MAX);
        let own = self.elements().get(own..).unwrap_or_default();
        let window = own.first().and_then(|root| root.bounds);
        for element in own.iter().skip(1) {
            let kind = match element.role {
                Role::Menu => "menu",
                Role::Dialog => "dialog",
                Role::Window => "window",
                Role::Button
                | Role::Link
                | Role::TextField
                | Role::CheckBox
                | Role::RadioButton
                | Role::ComboBox
                | Role::List
                | Role::ListItem
                | Role::Table
                | Role::MenuItem
                | Role::Tab
                | Role::TreeItem
                | Role::Slider
                | Role::Group
                | Role::Text
                | Role::Heading
                | Role::Image
                | Role::Document
                | Role::Other => continue,
            };
            let shown = (element.bounds.zip(window)).is_some_and(|(at, window)| meet(at, window));
            let Some(inside) = subtree(own, element.id).filter(|_| shown) else {
                continue;
            };
            if element.role == Role::Menu && !is_dropped_down(inside) {
                continue;
            }
            found.push(Surface {
                kind,
                name: &element.name,
                first: element.id,
                last: inside.last().map_or(element.id, |last| last.id),
            });
        }
        found
    }
}
