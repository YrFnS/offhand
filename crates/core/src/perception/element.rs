//! One element of an accessibility snapshot.

use super::role::Role;

/// What an element is doing right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    pub enabled: bool,
    /// True for the element that holds keyboard focus.
    pub focused: bool,
    /// True for a field that hides what is typed.
    pub password: bool,
    /// True for the root of a browser's window whose web page was not there
    /// in all the reads a snapshot has for it: what is listed below is the
    /// browser's own frame alone.
    pub page_unread: bool,
    /// True for the root of a browser's window that keeps its web page from
    /// other programs until it is started with a switch.
    pub page_withheld: bool,
    /// True for the root of a window that has more elements than one read
    /// of it takes, so that some are in no snapshot.
    pub elements_unread: bool,
    /// None for an element that cannot be checked, and for a box in a
    /// third, mixed state, which is neither: that one has
    /// `capabilities.toggle`.
    pub checked: Option<bool>,
    /// None for an element that cannot be expanded, and for one that is
    /// partly expanded, which is neither: that one has
    /// `capabilities.expand`.
    pub expanded: Option<bool>,
    /// None for an element that cannot be selected.
    pub selected: Option<bool>,
    /// How far down the element is scrolled, in percent: 0 is its top and
    /// 100 its end, and below 100 it goes on under what it shows. None for
    /// an element that does not scroll up and down, and where the app or
    /// the platform does not say.
    pub scrolled: Option<u8>,
    /// True for a row of a list whose other columns, which are its value,
    /// were not read in the time a snapshot has for them.
    pub columns_unread: bool,
    /// True for a list or a table with rows that its app made no element
    /// for, so that no snapshot holds them.
    pub rows_unread: bool,
    /// True for a text of which a snapshot has the start alone, or nothing.
    pub text_unread: bool,
}

impl Default for State {
    /// An enabled element with nothing else set.
    fn default() -> Self {
        Self {
            enabled: true,
            focused: false,
            password: false,
            page_unread: false,
            page_withheld: false,
            elements_unread: false,
            checked: None,
            expanded: None,
            selected: None,
            scrolled: None,
            columns_unread: false,
            rows_unread: false,
            text_unread: false,
        }
    }
}

/// A rectangle in screen points. `x` and `y` are signed: a second monitor
/// can sit left of or above the first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Bounds {
    /// True when the rectangle holds the screen point (`x`, `y`). Its left
    /// and top edges are inside it; its right and bottom edges, at
    /// `x + width` and `y + height`, are not.
    pub fn holds(&self, x: i32, y: i32) -> bool {
        let within = |start: i32, size: u32, at: i32| {
            (0..i64::from(size)).contains(&(i64::from(at) - i64::from(start)))
        };
        within(self.x, self.width, x) && within(self.y, self.height, y)
    }
}

/// The accessibility actions an element supports: one flag per
/// `platform::ElementAction`, but for `expand`, which stands for `Expand`
/// and `Collapse` both, `chosen` and `option_or_text`, which tell more of
/// `set_value`, and `typed`, which is no action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capabilities {
    pub press: bool,
    pub focus: bool,
    pub set_value: bool,
    /// The value set is the name of an option or a row, which is then
    /// chosen, as a click on it does: the element is a closed list, or one
    /// that goes on under what it shows, and takes no text.
    pub chosen: bool,
    /// The value set can be the name of an option, which is then chosen, or
    /// any other text: a combo box that does not say it takes options alone.
    pub option_or_text: bool,
    /// No action writes its text, and the keyboard does: a field of a web
    /// page on Linux. False for one that can only be read, and with
    /// `set_value`.
    pub typed: bool,
    pub scroll: bool,
    pub toggle: bool,
    pub expand: bool,
    pub select: bool,
}

impl Capabilities {
    /// True when the element supports at least one action.
    pub const fn any(self) -> bool {
        self.press
            || self.focus
            || self.set_value
            || self.scroll
            || self.toggle
            || self.expand
            || self.select
    }
}

/// An element as a snapshot lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    /// The number after `#` in a command: 1-based, in tree order.
    pub id: u32,
    /// How far below the snapshot's root the element sits; the root is 0.
    pub depth: u32,
    pub role: Role,
    /// The label a person would read.
    pub name: String,
    /// What the element holds, such as a field's text. Always None for a
    /// password field.
    pub value: Option<String>,
    pub state: State,
    /// None when the OS reports no place on screen.
    pub bounds: Option<Bounds>,
    pub capabilities: Capabilities,
}

impl Element {
    /// Whether it is a drop-down list whose options no accessibility action
    /// chooses: they are known only while it is open, and a click opens it.
    pub fn lists_when_open(&self) -> bool {
        let can = self.capabilities;
        self.role == Role::ComboBox && !can.set_value && !can.typed
    }
}
