//! Which of an element's own actions does what core asks for, by the names
//! its toolkit gives them and by what the element is. Nothing here asks the
//! bus.

use crate::mapping::{
    CHECK_BOX, CHECK_MENU_ITEM, COMBO_BOX, EXPANDABLE, FOCUSABLE, Facts, HAS_POPUP, MENU,
    MENU_ITEM, POPUP_MENU, PUSH_BUTTON, PUSH_BUTTON_MENU, RADIO_BUTTON, RADIO_MENU_ITEM,
    SELECTABLE, TOGGLE_BUTTON,
};

impl Facts {
    /// The number of the first of the element's actions that has one of
    /// `names`, trying the names in order.
    fn action_named(&self, names: &[&str]) -> Option<usize> {
        let at = |name: &&str| self.actions.iter().position(|action| action == name);
        names.iter().find_map(at)
    }

    /// The action that does what a click does. GTK 3 names it `click`
    /// for a button, a link and a menu item, `press` for a combo box. Not
    /// `activate`, which is what Enter does: on an entry it submits a
    /// form, and no click does that. Chromium names a click by what it
    /// does: `jump` on a link, `select` on an option, `check` on a radio
    /// button, and `uncheck` on the chosen one, which stays chosen.
    pub(crate) fn press_action(&self) -> Option<usize> {
        if self.opens_menu() {
            return None;
        }
        let mut names = vec!["click", "press", "jump", "select"];
        if self.role == RADIO_BUTTON {
            names.extend(["check", "uncheck"]);
        }
        self.action_named(&names)
    }

    /// The action that flips a checkable element. A switch has `toggle`.
    /// `click` flips a box, a toggle button and a check menu item, which
    /// is why it counts for those roles and for no other (not a radio
    /// button, which is only ever chosen); and a toggle button that is also expandable, GTK 3's
    /// expander, flips with `activate`.
    pub(crate) fn toggle_action(&self) -> Option<usize> {
        // A radio button is chosen and never unchosen: it has a `click` and
        // no toggle, as in UI Automation.
        let by_role = [CHECK_BOX, CHECK_MENU_ITEM, TOGGLE_BUTTON];
        let mut names = vec!["toggle"];
        if by_role.contains(&self.role) {
            // The last three are Chromium's, the last one of a mixed box.
            names.extend(["click", "press", "check", "uncheck", "dodefault"]);
        }
        if self.role == TOGGLE_BUTTON {
            names.push("activate");
        }
        let flips = self.checkable() && ![RADIO_BUTTON, RADIO_MENU_ITEM].contains(&self.role);
        (flips && !self.opens_menu())
            .then(|| self.action_named(&names))
            .flatten()
    }

    /// Whether pressing the element opens a menu or a list, which GTK 3
    /// opens with a grab of the pointer and the keyboard that no
    /// accessibility call can avoid or end (seen on a combo box, a menu
    /// bar's item and a menu button with a menu). Told by its role (combo
    /// box, menu, a button that opens a menu), by a child that is a menu
    /// (`menu_child`: GTK 3 lists a menu button's menu below it), and by
    /// the state `has popup`, which GTK 3 does not set and other toolkits
    /// may. A menu button with a popover does not grab and is not told.
    pub(crate) fn opens_menu(&self) -> bool {
        let by_role = [COMBO_BOX, MENU, PUSH_BUTTON_MENU].contains(&self.role);
        by_role || self.menu_child || self.has(HAS_POPUP)
    }

    /// Whether a child of this role says that its parent opens a menu.
    pub(crate) fn is_menu(role: u32) -> bool {
        [MENU, MENU_ITEM, POPUP_MENU].contains(&role)
    }

    /// Whether the element is a button that `popup::fill` asks about.
    pub(crate) fn may_hold_menu(&self) -> bool {
        self.action && [PUSH_BUTTON, TOGGLE_BUTTON].contains(&self.role)
    }

    /// The action that opens and closes an element that says it can be
    /// expanded: a tree row has `expand or contract`, and GTK 3's
    /// expander, a toggle button, `activate`. Each flips, so `act` looks
    /// at the state first.
    pub(crate) fn fold_action(&self) -> Option<usize> {
        let mut names = vec!["expand or contract"];
        if self.role == TOGGLE_BUTTON {
            names.push("activate");
        }
        self.has(EXPANDABLE)
            .then(|| self.action_named(&names))
            .flatten()
    }

    /// The action that selects the element: Chromium has one on an option,
    /// whose parent, when that is a group of options, selects nothing.
    pub(crate) fn select_action(&self) -> Option<usize> {
        self.action_named(&["select"])
    }

    /// Whether the element can be made the selected one: it is selectable
    /// and has an action that does it, or a parent that offers the Selection
    /// interface. A menu bar's item is not: selecting it opens its menu,
    /// with the grab.
    pub(crate) fn selectable(&self) -> bool {
        let by = self.parent_selects || self.select_action().is_some();
        self.has(SELECTABLE) && by && !self.opens_menu()
    }

    /// Whether the element can take keyboard focus: `GrabFocus` is a call
    /// of the Component interface.
    pub(crate) fn takes_focus(&self) -> bool {
        self.has(FOCUSABLE) && self.component
    }
}
