//! AT-SPI facts mapped onto core's role, state, capabilities and bounds.
//! Nothing here asks the bus. The numbers are AT-SPI's own, as
//! `atspi-constants.h` of at-spi2-core 2.60 has them; they are part of its
//! protocol and are never given to another role or state.

use offhand_core::perception::{Bounds, Capabilities, Role, State};

/// The roles this file tells apart by more than their core role.
const CHECK_BOX: u32 = 7;
const CHECK_MENU_ITEM: u32 = 8;
const PASSWORD_TEXT: u32 = 40;
const PROGRESS_BAR: u32 = 42;
const RADIO_BUTTON: u32 = 44;
const RADIO_MENU_ITEM: u32 = 45;
const TOGGLE_BUTTON: u32 = 62;
const LEVEL_BAR: u32 = 103;
const SWITCH: u32 = 130;

/// The AT-SPI roles core has a role for.
const ROLES: [(u32, Role); 53] = [
    (43, Role::Button),
    (TOGGLE_BUTTON, Role::Button),
    (129, Role::Button), // a button that opens a menu
    (88, Role::Link),
    (79, Role::TextField), // entry
    (61, Role::TextField), // text
    (PASSWORD_TEXT, Role::TextField),
    (CHECK_BOX, Role::CheckBox),
    (SWITCH, Role::CheckBox),
    (RADIO_BUTTON, Role::RadioButton),
    (11, Role::ComboBox),
    (31, Role::List),
    (98, Role::List), // list box
    (32, Role::ListItem),
    (90, Role::ListItem), // table row
    (33, Role::Menu),
    (34, Role::Menu), // menu bar
    (41, Role::Menu), // popup menu
    (35, Role::MenuItem),
    (CHECK_MENU_ITEM, Role::MenuItem),
    (RADIO_MENU_ITEM, Role::MenuItem),
    (59, Role::MenuItem), // tear-off menu item
    (37, Role::Tab),      // page tab
    (91, Role::TreeItem),
    (51, Role::Slider),
    (23, Role::Window), // frame
    (69, Role::Window),
    (16, Role::Dialog),
    (2, Role::Dialog),  // alert
    (9, Role::Dialog),  // color chooser
    (19, Role::Dialog), // file chooser
    (22, Role::Dialog), // font chooser
    (39, Role::Group),  // panel
    (20, Role::Group),  // filler
    (99, Role::Group),  // grouping
    (85, Role::Group),  // section
    (87, Role::Group),  // form
    (49, Role::Group),  // scroll pane
    (53, Role::Group),  // split pane
    (68, Role::Group),  // viewport
    (29, Role::Text),   // label
    (116, Role::Text),  // static
    (73, Role::Text),   // paragraph
    (83, Role::Text),   // heading
    (81, Role::Text),   // caption
    (27, Role::Image),
    (26, Role::Image),    // icon
    (82, Role::Document), // document frame
    (92, Role::Document), // spreadsheet
    (93, Role::Document), // presentation
    (94, Role::Document), // text document
    (95, Role::Document), // web page
    (96, Role::Document), // email
];

/// The states read here, each by the number of its bit.
const CHECKED: u32 = 4;
const EDITABLE: u32 = 7;
const ENABLED: u32 = 8;
const EXPANDABLE: u32 = 9;
const EXPANDED: u32 = 10;
const FOCUSABLE: u32 = 11;
const FOCUSED: u32 = 12;
const PRESSED: u32 = 20;
const SELECTABLE: u32 = 22;
const SELECTED: u32 = 23;
const SENSITIVE: u32 = 24;
const SHOWING: u32 = 25;
const VISIBLE: u32 = 30;
const MANAGES_DESCENDANTS: u32 = 31;
const INDETERMINATE: u32 = 32;
const CHECKABLE: u32 = 41;
const READ_ONLY: u32 = 43;

/// What AT-SPI says of one element, before it is mapped.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Facts {
    pub(crate) role: u32,
    /// The state `n` in bit `n`.
    pub(crate) states: u64,
    /// The interfaces the element offers, by the last word of their names.
    pub(crate) action: bool,
    pub(crate) editable_text: bool,
    pub(crate) value: bool,
    /// The element is inside a password field.
    pub(crate) inside_password: bool,
    /// Left, top, width and height, as the Component interface gives them.
    pub(crate) extents: Option<(i32, i32, i32, i32)>,
}

/// Where an element's value is read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Held {
    /// The text it holds: it offers the EditableText interface.
    Text,
    /// The number it stands at: it offers the Value interface.
    Number,
    /// It has no value, or one that is never read: a password's.
    Nothing,
}

impl Facts {
    /// The interfaces as an element lists them, by their whole names.
    pub(crate) fn offer(&mut self, interfaces: &[String]) {
        let offers = |name: &str| interfaces.iter().any(|offered| offered == name);
        self.action = offers("org.a11y.atspi.Action");
        self.editable_text = offers("org.a11y.atspi.EditableText");
        self.value = offers("org.a11y.atspi.Value");
    }

    fn has(&self, state: u32) -> bool {
        self.states & (1 << state) != 0
    }

    /// A password field, or an element inside one: AT-SPI marks the field
    /// by its role, `password text`, and has no state for it.
    pub(crate) fn password(&self) -> bool {
        self.inside_password || self.role == PASSWORD_TEXT
    }

    /// Whether the element says it makes its children as they are asked
    /// for, as a table does: it may have more than can be listed.
    pub(crate) fn manages_descendants(&self) -> bool {
        self.has(MANAGES_DESCENDANTS)
    }

    /// Whether the element can be checked: it says so, it is checked or
    /// mixed, or its role is one that is checked.
    fn checkable(&self) -> bool {
        let by_role = [
            CHECK_BOX,
            CHECK_MENU_ITEM,
            RADIO_BUTTON,
            RADIO_MENU_ITEM,
            TOGGLE_BUTTON,
            SWITCH,
        ];
        self.has(CHECKABLE) || self.has(INDETERMINATE) || self.on() || by_role.contains(&self.role)
    }

    /// Checked. A toggle button says `pressed` where a box says `checked`.
    fn on(&self) -> bool {
        self.has(CHECKED) || (self.role == TOGGLE_BUTTON && self.has(PRESSED))
    }

    pub(crate) fn held(&self) -> Held {
        if self.password() {
            Held::Nothing
        } else if self.editable_text {
            Held::Text
        } else if self.value {
            Held::Number
        } else {
            Held::Nothing
        }
    }

    pub(crate) fn state(&self) -> State {
        State {
            // `sensitive` is the state for "the person can use it". A box
            // that is mixed is sensitive and not `enabled`, which says that
            // what it shows stands for the app's state.
            enabled: self.has(SENSITIVE) || self.has(ENABLED),
            focused: self.has(FOCUSED),
            password: self.password(),
            // Mixed is neither.
            checked: (self.checkable() && !self.has(INDETERMINATE)).then(|| self.on()),
            expanded: (self.has(EXPANDABLE) || self.has(EXPANDED)).then(|| self.has(EXPANDED)),
            selected: (self.has(SELECTABLE) || self.has(SELECTED)).then(|| self.has(SELECTED)),
        }
    }

    pub(crate) fn capabilities(&self) -> Capabilities {
        let (toggle, select) = (self.checkable(), self.has(SELECTABLE));
        // A bar that shows how far something is offers the Value interface
        // as a slider does, and nothing sets it.
        let shows_only = [PROGRESS_BAR, LEVEL_BAR].contains(&self.role);
        Capabilities {
            press: self.action || toggle || select,
            focus: self.has(FOCUSABLE),
            set_value: (self.editable_text && self.has(EDITABLE))
                || (self.value && !shows_only && !self.has(READ_ONLY)),
            // AT-SPI has no interface that scrolls an element's content.
            scroll: false,
            toggle,
            expand: self.has(EXPANDABLE),
            select,
        }
    }

    /// The element's place in the pixels of the screen, or None when it
    /// has none: it is not shown, or its rectangle covers no pixel.
    pub(crate) fn bounds(&self) -> Option<Bounds> {
        let shown = self.has(SHOWING) && self.has(VISIBLE);
        self.extents.filter(|_| shown).and_then(rectangle)
    }
}

/// Left, top, width and height as bounds, or None when they cover no
/// pixel.
pub(crate) fn rectangle((x, y, width, height): (i32, i32, i32, i32)) -> Option<Bounds> {
    let (width, height) = (u32::try_from(width).ok()?, u32::try_from(height).ok()?);
    (width > 0 && height > 0).then_some(Bounds {
        x,
        y,
        width,
        height,
    })
}

/// The role for an AT-SPI role. One core has no role for, or one newer
/// than `ROLES`, is `Other`.
pub(crate) fn role(role: u32) -> Role {
    ROLES
        .iter()
        .find(|(known, _)| *known == role)
        .map_or(Role::Other, |(_, role)| *role)
}
