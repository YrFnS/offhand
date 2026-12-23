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
}

impl Default for State {
    /// An enabled element with nothing else set.
    fn default() -> Self {
        Self {
            enabled: true,
            focused: false,
            password: false,
            checked: None,
            expanded: None,
            selected: None,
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
/// and `Collapse` both, `chosen`, which tells more of `set_value`, and
/// `typed`, which is no action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capabilities {
    pub press: bool,
    pub focus: bool,
    pub set_value: bool,
    /// The value set is the name of an option, which is then chosen, as a
    /// click on it does: the element is a closed list and takes no text.
    pub chosen: bool,
    /// No action writes its text, and the keyboard does: a field of a web
    /// page on Linux. False for one that can only be read.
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
