//! The JSON form of a snapshot: every field of every element, as the `data`
//! of the envelope in `output`. Handles are not part of it.

use serde_json::{Value, json};

use super::cut::Most;
use super::element::{Bounds, Capabilities, Element, State};
use super::view::View;

impl View<'_> {
    /// `elements`, each with its `depth` in the snapshot, then `total` (how
    /// many the filter kept) and `cut_after` (the last id printed when the
    /// cap dropped the rest, otherwise null).
    /// When the cap kept what is on screen first, `outside_view` says how
    /// many of those it dropped are off screen; otherwise there is no such
    /// key.
    /// `page_unread` is true when a browser's web page was not there yet, so
    /// that only its frame is listed; otherwise there is no such key.
    /// `page_withheld` is true when a browser keeps its page to itself
    /// (`State::page_withheld`); otherwise there is no such key.
    /// `elements_unread` is true when a window has more elements than one
    /// read of it takes; otherwise there is no such key.
    /// `columns_unread` says of how many rows of the snapshot, printed or
    /// not, the columns were not read; with none there is no such key.
    /// In a search, `rows_unread` and `text_unread` hold the ids of the lists
    /// and of the texts it did not look through whole (see `unsearched`);
    /// with none there is no such key.
    /// A snapshot that holds what windows its window owns has `owned` too
    /// (see `owned`); any other has no such key.
    pub fn to_json(&self) -> Value {
        let elements: Vec<Value> = self
            .elements
            .iter()
            .map(|element| element_json(element, self.most))
            .collect();
        let mut form = json!({
            "elements": elements,
            "total": self.total,
            "cut_after": self.cut_after(),
        });
        if let Some(outside) = self.outside {
            form["outside_view"] = outside.into();
        }
        if self.page_unread() {
            form["page_unread"] = true.into();
        }
        if self.page_withheld() {
            form["page_withheld"] = true.into();
        }
        if self.elements_unread() {
            form["elements_unread"] = true.into();
        }
        if self.columns_unread() > 0 {
            form["columns_unread"] = self.columns_unread().into();
        }
        for (key, ids) in self.unsearched.json() {
            if let Some(ids) = ids {
                form[key] = ids;
            }
        }
        if let Some(owned) = self.owned_json() {
            form["owned"] = owned;
        }
        form
    }
}

/// Every struct is taken apart by field, so a new field stops the build
/// here.
fn element_json(element: &Element, most: Most) -> Value {
    let Element {
        id,
        depth,
        role,
        // `most` cuts the two.
        name: _,
        value: _,
        state,
        bounds,
        capabilities,
    } = element;
    let State {
        enabled,
        focused,
        password,
        page_unread,
        page_withheld,
        elements_unread,
        checked,
        expanded,
        selected,
        scrolled,
        columns_unread,
        rows_unread,
        text_unread,
    } = state;
    let Capabilities {
        press,
        focus,
        set_value,
        // The command that does it is `set` in all three cases.
        chosen: _,
        option_or_text: _,
        typed: _,
        scroll,
        toggle,
        expand,
        select,
    } = capabilities;
    let bounds = bounds.map(|bounds| {
        let Bounds {
            x,
            y,
            width,
            height,
        } = bounds;
        json!({ "x": x, "y": y, "width": width, "height": height })
    });
    let mut form = json!({
        "id": id,
        "depth": depth,
        "role": role.word(),
        "name": most.name(element),
        "value": most.value(element),
        "state": {
            "enabled": enabled,
            "focused": focused,
            "password": password,
            "checked": checked,
            "expanded": expanded,
            "selected": selected,
        },
        "bounds": bounds,
        "capabilities": {
            "press": press,
            "focus": focus,
            "set_value": set_value,
            "scroll": scroll,
            "toggle": toggle,
            "expand": expand,
            "select": select,
        },
    });
    // Only where there is something to say: every element pays for a key.
    if *page_unread {
        form["state"]["page_unread"] = true.into();
    }
    if *page_withheld {
        form["state"]["page_withheld"] = true.into();
    }
    if *elements_unread {
        form["state"]["elements_unread"] = true.into();
    }
    if let Some(percent) = scrolled {
        form["state"]["scrolled"] = (*percent).into();
    }
    if *columns_unread {
        form["state"]["columns_unread"] = true.into();
    }
    if *rows_unread {
        form["state"]["rows_unread"] = true.into();
    }
    if *text_unread {
        form["state"]["text_unread"] = true.into();
    }
    form
}
