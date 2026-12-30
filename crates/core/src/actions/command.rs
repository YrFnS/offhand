//! The commands a caller can write, as data.

use super::hold::{Hold, Release};
use super::key::{KeyPress, Modifiers};
use super::name::NamedLine;
use super::shape::Shape;

/// Where a command acts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// `#12`: element 12 of the latest snapshot.
    Element(u32),
    /// `640,400`: a pixel of the picture `observe` returned of the
    /// session's window, counted from its top left. A session takes one
    /// only while that picture is the one of its current snapshot.
    Point { x: u32, y: u32 },
}

/// A mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Button {
    #[default]
    Left,
    Right,
    Middle,
}

/// A scroll direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl Direction {
    pub(super) fn parse(word: &str) -> Option<Self> {
        match word {
            "up" => Some(Self::Up),
            "down" => Some(Self::Down),
            "left" => Some(Self::Left),
            "right" => Some(Self::Right),
            _ => None,
        }
    }
}

/// What a line asks of one element's own state: whether it is checked,
/// expanded or selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateVerb {
    /// Flips a check box or a switch.
    Toggle,
    /// Leaves it checked, whatever it was.
    Check,
    /// Leaves it unchecked, whatever it was.
    Uncheck,
    /// Leaves it expanded, whatever it was.
    Expand,
    /// Leaves it collapsed, whatever it was.
    Collapse,
    Select,
}

impl StateVerb {
    pub const ALL: [Self; 6] = [
        Self::Toggle,
        Self::Check,
        Self::Uncheck,
        Self::Expand,
        Self::Collapse,
        Self::Select,
    ];

    /// The verb as a command line starts with it.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Toggle => "toggle",
            Self::Check => "check",
            Self::Uncheck => "uncheck",
            Self::Expand => "expand",
            Self::Collapse => "collapse",
            Self::Select => "select",
        }
    }
}

/// The least width and the least height, in screen points, that
/// `window resize` takes, and that `window move` and `window resize` leave
/// of the window on one display: less would show too little for anybody
/// to see the window or bring it back.
// Fixed: it keeps what the agent does in the person's sight, and the agent can
// edit the config file.
pub const WINDOW_SIDE_LEAST: u32 = 64;

/// What a `window` line asks of the session's own window as a whole. A
/// line can name no other window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowChange {
    /// Brings it in front of the other windows, where it takes the keyboard.
    Front,
    /// Puts the top left corner of its rectangle at a screen point.
    Move {
        x: i32,
        y: i32,
    },
    /// Gives its rectangle a width and a height, in screen points.
    Resize {
        width: u32,
        height: u32,
    },
    Minimize,
    Maximize,
    /// Leaves it neither minimized nor maximized.
    Restore,
}

/// What a `clipboard` line does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Clip {
    /// Answers with the text that is there.
    Get,
    /// Puts this text there until the batch ends.
    Set(String),
    /// Leaves nothing there until the batch ends.
    Clear,
}

/// One parsed command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Click {
        target: Target,
        button: Button,
        double: bool,
        modifiers: Modifiers,
    },
    Move {
        target: Target,
        /// Whether a `hold` line has a mouse button down by then, so that
        /// this ends a drag. A session fills it in, and no line says it.
        drops: bool,
    },
    Drag {
        from: Target,
        to: Target,
    },
    Scroll {
        /// None scrolls wherever the pointer is.
        target: Option<Target>,
        direction: Direction,
        /// None uses the configured default.
        amount: Option<u32>,
    },
    Type {
        text: String,
    },
    Set {
        element: u32,
        value: String,
    },
    Key {
        presses: Vec<KeyPress>,
    },
    /// `hold shift`, `hold w` or `hold mouse #3` (see `session::hold`).
    Hold {
        what: Hold,
    },
    /// `release`, `release shift` or `release mouse`.
    Release {
        what: Release,
    },
    Focus {
        element: u32,
    },
    /// `toggle`, `check`, `uncheck`, `expand`, `collapse` or `select`.
    State {
        verb: StateVerb,
        element: u32,
    },
    /// `window front`, `window move 100,80`, `window resize 900x600`,
    /// `window minimize`, `window maximize` or `window restore`.
    Window {
        change: WindowChange,
    },
    Open {
        what: String,
    },
    /// `upload "/whole/path"`: that file, in the dialog that asks for one
    /// (see `session::upload`).
    Upload {
        path: String,
    },
    /// `close "App"`: every window of that app (see `session::close`).
    Close {
        app: String,
    },
    /// `clipboard get`, `clipboard set "text"` or `clipboard clear` (see
    /// `session::clipboard`).
    Clipboard {
        does: Clip,
    },
    Wait {
        millis: u32,
    },
    /// `wait "text"`: until an element whose name or value holds the text
    /// is there, or with `gone` until none is.
    WaitFor {
        text: String,
        gone: bool,
        /// None waits as long as `limits.wait_millis` allows.
        millis: Option<u32>,
    },
    /// `circle`, `box`, `arrow`, `highlight`, `note` or `say`: a shape or a
    /// text over the person's screen (see `session::guide`).
    Shape(Shape),
    /// `clear`: takes every shape away.
    Clear,
    /// One of the lines above that take an element, which it calls by its
    /// name: `click button "Select"`.
    Named(NamedLine),
    Confirm {
        question: String,
    },
}
