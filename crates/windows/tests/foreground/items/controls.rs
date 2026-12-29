//! The items `items` calls: which elements they are in each window, and
//! how the one to call is found.

use std::thread::sleep;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    UIA_ComboBoxControlTypeId, UIA_ListItemControlTypeId, UIA_TabItemControlTypeId,
    UIA_TreeItemControlTypeId,
};

use super::SETTLE;
use crate::uia::By::{self, Kind, Named};
use crate::uia::{self, Action, Element, Uia};

/// One kind of item. A call goes to the first of `items` that is not
/// selected, so that choosing it shows, or to the first when none says so.
pub struct Control {
    pub name: &'static str,
    pub items: &'static [By],
    /// What to expand when no item is in the tree.
    pub opener: Option<By>,
}

const fn of(name: &'static str, items: &'static [By]) -> Control {
    Control {
        name,
        items,
        opener: None,
    }
}

/// The items every window of `items_*.ps1` and `items.html` has.
pub const TAB: Control = of(
    "tab",
    &[
        Named(UIA_TabItemControlTypeId, "North"),
        Named(UIA_TabItemControlTypeId, "South"),
    ],
);
pub const TREE: Control = of(
    "tree-item",
    &[
        Named(UIA_TreeItemControlTypeId, "Fruit"),
        Named(UIA_TreeItemControlTypeId, "Grain"),
    ],
);
pub const LIST: Control = of(
    "list-item",
    &[
        Named(UIA_ListItemControlTypeId, "Red"),
        Named(UIA_ListItemControlTypeId, "Green"),
    ],
);
/// The items of the list view that only `items_forms.ps1` has: list items
/// as those of its list box are, of another control.
pub const VIEW: Control = of(
    "list-view-item",
    &[
        Named(UIA_ListItemControlTypeId, "Oak"),
        Named(UIA_ListItemControlTypeId, "Elm"),
    ],
);
/// The fonts of Character Map, which are in the tree while their list is open.
pub const OPEN_LIST: Control = Control {
    name: "open-list-item",
    items: &[Kind(UIA_ListItemControlTypeId)],
    opener: Some(Named(UIA_ComboBoxControlTypeId, "Font :")),
};

/// The item of `control` to call, with its list opened when it has to be.
pub fn target(uia: &Uia, window: HWND, control: &Control) -> Result<Element, String> {
    let pick = || {
        let found = |by: &By| uia.all(window, *by);
        let all: Vec<Element> = control.items.iter().flat_map(found).collect();
        let unselected = |item: &&Element| {
            uia::state(Action::Select, item).is_ok_and(|selected| selected == "false")
        };
        all.iter().find(unselected).or(all.first()).cloned()
    };
    if let Some(found) = pick() {
        return Ok(found);
    }
    // What the window does hold, to tell a wrong name or kind from no item.
    let missing = |opened: &str| {
        let holds = uia.census(window, 40);
        format!("the element was not found{opened}; its window holds {holds:?}")
    };
    let opener = control.opener.and_then(|by| uia.first(window, by));
    let opener = opener.ok_or_else(|| missing(""))?;
    let opened = uia::expand(&opener);
    sleep(SETTLE);
    pick().ok_or_else(|| {
        missing(&format!(
            ", also once its holder was asked to open: {opened:?}"
        ))
    })
}
