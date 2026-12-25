//! AT-SPI facts mapped onto core's role, state, capabilities and bounds.
//! Nothing here asks the bus. The numbers are AT-SPI's own, as
//! `atspi-constants.h` of at-spi2-core 2.60 has them; they are part of its
//! protocol and are never given to another role or state.

use offhand_core::perception::{Bounds, Capabilities, Role, State};

/// The roles this file tells apart by more than their core role.
pub(crate) const CHECK_BOX: u32 = 7;
pub(crate) const CHECK_MENU_ITEM: u32 = 8;
pub(crate) const COMBO_BOX: u32 = 11;
pub(crate) const MENU: u32 = 33;
pub(crate) const MENU_ITEM: u32 = 35;
pub(crate) const POPUP_MENU: u32 = 41;
pub(crate) const PUSH_BUTTON: u32 = 43;
pub(crate) const PUSH_BUTTON_MENU: u32 = 129;
const PASSWORD_TEXT: u32 = 40;
const PROGRESS_BAR: u32 = 42;
pub(crate) const RADIO_BUTTON: u32 = 44;
pub(crate) const RADIO_MENU_ITEM: u32 = 45;
pub(crate) const PANEL: u32 = 39;
pub(crate) const SCROLL_PANE: u32 = 49;
const SEPARATOR: u32 = 50;
const ENTRY: u32 = 79;
const TABLE_CELL: u32 = 56;
pub(crate) const TOGGLE_BUTTON: u32 = 62;
pub(crate) const FRAME: u32 = 23;
pub(crate) const WEB_PAGE: u32 = 95;
const LEVEL_BAR: u32 = 103;
const SWITCH: u32 = 130;

const HEADING: u32 = 83;

/// The AT-SPI roles core has a role for.
const ROLES: [(u32, Role); 55] = [
    (43, Role::Button),
    (TOGGLE_BUTTON, Role::Button),
    (129, Role::Button), // a button that opens a menu
    (88, Role::Link),
    (ENTRY, Role::TextField),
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
    (55, Role::Table),
    (66, Role::Table), // tree table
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
    (FRAME, Role::Window),
    (69, Role::Window),
    (16, Role::Dialog),
    (2, Role::Dialog),  // alert
    (9, Role::Dialog),  // color chooser
    (19, Role::Dialog), // file chooser
    (22, Role::Dialog), // font chooser
    (PANEL, Role::Group),
    (20, Role::Group), // filler
    (99, Role::Group), // grouping
    (85, Role::Group), // section
    (87, Role::Group), // form
    (SCROLL_PANE, Role::Group),
    (53, Role::Group), // split pane
    (68, Role::Group), // viewport
    (29, Role::Text),  // label
    (116, Role::Text), // static
    (73, Role::Text),  // paragraph
    (HEADING, Role::Text),
    (81, Role::Text), // caption
    (27, Role::Image),
    (26, Role::Image),    // icon
    (82, Role::Document), // document frame
    (92, Role::Document), // spreadsheet
    (93, Role::Document), // presentation
    (94, Role::Document), // text document
    (WEB_PAGE, Role::Document),
    (96, Role::Document), // email
];

/// The states read here, each by the number of its bit.
const ACTIVE: u32 = 1;
const CHECKED: u32 = 4;
const EDITABLE: u32 = 7;
const ENABLED: u32 = 8;
pub(crate) const EXPANDABLE: u32 = 9;
const EXPANDED: u32 = 10;
pub(crate) const FOCUSABLE: u32 = 11;
const FOCUSED: u32 = 12;
const PRESSED: u32 = 20;
pub(crate) const SELECTABLE: u32 = 22;
const SELECTED: u32 = 23;
const SENSITIVE: u32 = 24;
const SHOWING: u32 = 25;
const VISIBLE: u32 = 30;
const MANAGES_DESCENDANTS: u32 = 31;
const INDETERMINATE: u32 = 32;
const CHECKABLE: u32 = 41;
pub(crate) const HAS_POPUP: u32 = 42;
const READ_ONLY: u32 = 43;

/// What AT-SPI says of one element, before it is mapped.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Facts {
    pub(crate) role: u32,
    /// The state `n` in bit `n`.
    pub(crate) states: u64,
    /// The interfaces the element offers, by the last word of their names.
    pub(crate) action: bool,
    pub(crate) component: bool,
    pub(crate) editable_text: bool,
    pub(crate) selection: bool,
    pub(crate) table: bool,
    pub(crate) text: bool,
    pub(crate) value: bool,
    /// The names of its actions, in the order `DoAction` numbers them, as
    /// the toolkit gives them and in lower case. Read apart from the rest
    /// (`action_names`); empty until then.
    pub(crate) actions: Vec<String>,
    /// A child of the element is a menu or a menu item (`popup::fill`).
    pub(crate) menu_child: bool,
    /// A drop-down list shows its options as the items of a menu below it
    /// (`combo::fill`), and the name of the one it has.
    pub(crate) options: bool,
    pub(crate) option: Option<String>,
    /// The element it was listed under offers the Selection interface,
    /// which is what selects it.
    pub(crate) parent_selects: bool,
    /// The element is inside a password field.
    pub(crate) inside_password: bool,
    /// Left, top, width and height, as the Component interface gives them.
    pub(crate) extents: Option<(i32, i32, i32, i32)>,
}

/// Where an element's value is read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Held {
    /// The text it holds: it offers the EditableText interface, or is a
    /// cell or a field that offers the Text interface.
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
        self.component = offers("org.a11y.atspi.Component");
        self.editable_text = offers("org.a11y.atspi.EditableText");
        self.selection = offers("org.a11y.atspi.Selection");
        self.table = offers("org.a11y.atspi.Table");
        self.text = offers("org.a11y.atspi.Text");
        self.value = offers("org.a11y.atspi.Value");
    }

    pub(crate) fn has(&self, state: u32) -> bool {
        self.states & (1 << state) != 0
    }

    /// A password field, or an element inside one: AT-SPI marks the field
    /// by its role, `password text`, and has no state for it.
    pub(crate) fn password(&self) -> bool {
        self.inside_password || self.role == PASSWORD_TEXT
    }

    /// A cell of a table, whose text a spreadsheet does not let be written.
    pub(crate) fn is_cell(&self) -> bool {
        self.role == TABLE_CELL
    }

    /// A field of a web page, or a list that can be typed into. Chromium
    /// offers no EditableText on one, and gives what it holds as Text.
    fn is_field(&self) -> bool {
        self.role == ENTRY || (self.role == COMBO_BOX && self.has(EDITABLE))
    }

    /// Whether the keyboard writes into it and no call of the bus does.
    fn takes_typing(&self) -> bool {
        let field = self.password() || (self.text && self.is_field());
        field && self.has(EDITABLE) && self.takes_focus() && !self.sets()
    }

    /// Whether a call of the bus sets what it holds.
    fn sets(&self) -> bool {
        self.writes_text() || self.writes_number() || self.options
    }

    /// Whether the element says it makes its children as they are asked
    /// for, as a table does: it may have more than can be listed.
    pub(crate) fn manages_descendants(&self) -> bool {
        self.has(MANAGES_DESCENDANTS)
    }

    /// Whether the element can be checked: it says so, it is checked or
    /// mixed, or its role is one that is checked.
    pub(crate) fn checkable(&self) -> bool {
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
        } else if self.editable_text || (self.text && (self.is_cell() || self.is_field())) {
            Held::Text
        } else if self.holds_number() {
            Held::Number
        } else {
            Held::Nothing
        }
    }

    pub(crate) fn state(&self) -> State {
        State {
            // `sensitive` is the state for "the person can use it". A box
            // that is mixed is sensitive and not `enabled`, which says that
            // what it shows stands for the app's state. Chromium says
            // neither of a field that can be read, copied and clicked and
            // only not written.
            enabled: self.has(SENSITIVE)
                || self.has(ENABLED)
                || (self.is_field() && self.has(READ_ONLY)),
            focused: self.has(FOCUSED),
            password: self.password(),
            // Nothing here tells a page that is still to come from none.
            page_unread: false,
            // One element does not know these: `tree` says them of the root.
            page_withheld: false,
            elements_unread: false,
            // Mixed is neither.
            checked: (self.checkable() && !self.has(INDETERMINATE)).then(|| self.on()),
            expanded: (self.has(EXPANDABLE) || self.has(EXPANDED)).then(|| self.has(EXPANDED)),
            selected: (self.has(SELECTABLE) || self.has(SELECTED)).then(|| self.has(SELECTED)),
            // AT-SPI says nothing of it.
            scrolled: None,
            columns_unread: false,
            // `tree` says in words which part of a big table it holds.
            rows_unread: false,
            text_unread: false,
        }
    }

    /// The window is the active one: the frame says so.
    pub(crate) fn active(&self) -> bool {
        self.has(ACTIVE)
    }

    /// Whether the element holds text that can be replaced.
    pub(crate) fn writes_text(&self) -> bool {
        self.editable_text && self.has(EDITABLE)
    }

    /// Whether the element stands at a number. LibreOffice offers the Value
    /// interface on every item of its menus and toolbars, the lines between
    /// them too, and answers 0 or 1 for each.
    fn holds_number(&self) -> bool {
        let is_item = matches!(role(self.role), Role::Button | Role::Menu | Role::MenuItem)
            || [PANEL, SEPARATOR].contains(&self.role);
        self.value && !is_item
    }

    /// Whether the element holds a number that can be replaced. A bar that
    /// shows how far something is offers the Value interface as a slider
    /// does, and nothing sets it.
    pub(crate) fn writes_number(&self) -> bool {
        let shows_only = [PROGRESS_BAR, LEVEL_BAR].contains(&self.role);
        self.holds_number() && !shows_only && !self.has(READ_ONLY)
    }

    pub(crate) fn capabilities(&self) -> Capabilities {
        let (toggle, select) = (self.toggle_action().is_some(), self.selectable());
        Capabilities {
            press: self.press_action().is_some() || toggle || select,
            focus: self.takes_focus(),
            set_value: self.sets(),
            chosen: self.options,
            option_or_text: false,
            typed: self.takes_typing(),
            // AT-SPI has no interface that scrolls an element's content.
            scroll: false,
            toggle,
            expand: self.fold_action().is_some(),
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

/// The role a snapshot lists for the element `name`: that of `role`, but for
/// a heading, whose words are read as those of any text.
pub(crate) fn listed(number: u32, name: &str) -> Role {
    if number == HEADING && name.contains(char::is_alphabetic) {
        Role::Heading
    } else {
        role(number)
    }
}

/// The role for an AT-SPI role. One core has no role for, or one newer
/// than `ROLES`, is `Other`.
pub(crate) fn role(role: u32) -> Role {
    ROLES
        .iter()
        .find(|(known, _)| *known == role)
        .map_or(Role::Other, |(_, role)| *role)
}
