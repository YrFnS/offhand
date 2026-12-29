//! The items `items` calls: which elements they are in each window, and
//! how the one to call is found.

use std::thread::sleep;
use std::time::Duration;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    UIA_ComboBoxControlTypeId, UIA_ListItemControlTypeId, UIA_TabItemControlTypeId,
    UIA_TreeItemControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{GA_ROOTOWNER, GetAncestor, IsWindowVisible};

use super::SETTLE;
use crate::apps;
use crate::uia::By::{self, Id, Kind, Named};
use crate::uia::{self, Action, Element, Uia};

/// One kind of item. A call goes to the first of `items` that is not
/// selected, so that choosing it shows, or to the first when none says so.
pub struct Control {
    pub name: &'static str,
    pub items: &'static [By],
    /// What holds the items in a list that has to be opened: a combo box.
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

/// The options of the combo box whose `AutomationId` is `combo`, which
/// `items_forms.ps1` and `items.html` have: items of a drop-down list, as
/// the fonts of Character Map are, of other frameworks.
pub const DROP: Control = Control {
    name: "drop-down-item",
    items: &[
        Named(UIA_ListItemControlTypeId, "Pine"),
        Named(UIA_ListItemControlTypeId, "Fir"),
    ],
    opener: Some(Id("combo")),
};
/// The options of the list that `items.html` makes of other elements.
pub const ARIA: Control = of(
    "aria-option",
    &[
        Named(UIA_ListItemControlTypeId, "Flint"),
        Named(UIA_ListItemControlTypeId, "Chalk"),
    ],
);

/// How long an item that is not there yet is looked for.
const OPENS: Duration = Duration::from_secs(2);

/// The windows that are shown and that `window` owns.
fn owned(window: HWND) -> Vec<HWND> {
    let owned = |at: &HWND| {
        // SAFETY: a handle that names no window makes each call fail.
        let (shown, owner) = unsafe { (IsWindowVisible(*at), GetAncestor(*at, GA_ROOTOWNER)) };
        *at != window && shown.as_bool() && owner == window
    };
    apps::top_level().into_iter().filter(owned).collect()
}

/// The item of `control` to call, and what was done to open its list: a
/// list that has an opener is open when its item is called.
pub fn target(uia: &Uia, window: HWND, control: &Control) -> Result<(Element, String), String> {
    let opened = control.opener.map_or_else(String::new, |by| {
        let opened = uia.first(window, by).map(|opener| uia::expand(&opener));
        // An open list is left as it is.
        if !matches!(opened, Some(Ok(false))) {
            sleep(SETTLE);
        }
        format!("what holds its list was found and asked to open, or was open: {opened:?}")
    });
    let found = |place: HWND| -> Vec<Element> {
        let found = |by: &By| uia.all(place, *by);
        control.items.iter().flat_map(found).collect()
    };
    // In the window, or else in one it owns: Firefox shows the options of an
    // open list in a window of their own. A list that was just opened may
    // take as long to show them as `choose.rs` gives it.
    let look = || {
        let places = [window].into_iter().chain(owned(window));
        places.map(found).find(|all| !all.is_empty())
    };
    let all = apps::wait_for(OPENS, look).unwrap_or_default();
    let unselected = |item: &&Element| {
        uia::state(Action::Select, item).is_ok_and(|selected| selected == "false")
    };
    let item = all.iter().find(unselected).or(all.first()).cloned();
    // What the window does hold, to tell a wrong name or kind from no item.
    let missing = || {
        let holds = uia.census(window, 40);
        let owns = owned(window).into_iter().map(|place| uia.census(place, 40));
        let owns: Vec<Vec<String>> = owns.collect();
        format!(
            "the element was not found | {opened} | its window holds {holds:?} | the windows \
             it owns hold {owns:?}"
        )
    };
    let item = item.ok_or_else(missing)?;
    Ok((item, opened))
}
