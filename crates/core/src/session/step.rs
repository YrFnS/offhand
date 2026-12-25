//! What a line does once it passed the checks of `admit`.

use std::time::Duration;

use super::close::Closing;
use super::fresh::Spot;
use super::point::Place;
use crate::actions::{Button, Clip, Direction, Key, KeyPress, Modifiers, Release, WindowChange};
use crate::perception::Element;
use crate::platform::{ElementAction, ElementHandle, OpenTarget};

/// A line that passed every check. `admit` is the only place one is made,
/// so nothing reaches the platform around the safety gate.
#[derive(Debug)]
pub(super) enum Step<'a> {
    Click {
        on: Place,
        button: Button,
        double: bool,
        modifiers: Modifiers,
    },
    Move {
        to: Place,
    },
    /// `hold`, in drive mode only (see `hold`).
    Hold(Holds),
    Release(Release),
    Drag {
        from: Place,
        to: Place,
    },
    Scroll {
        /// None names no place. Background and drive mode refuse it: the
        /// wheel would turn wherever the pointer is.
        on: Option<Place>,
        direction: Direction,
        amount: u32,
    },
    /// `on`, for both: the element the keys are posted to on the agent's own
    /// desktop (see `own_input`), None elsewhere. `judged`: what has the keyboard.
    Type {
        text: &'a str,
        on: Option<ElementHandle>,
        judged: Option<Element>,
    },
    Key {
        presses: &'a [KeyPress],
        on: Option<ElementHandle>,
        judged: Option<Element>,
    },
    /// `set`, `focus` or a change of an element's state: one accessibility
    /// action, in background and drive.
    Act {
        handle: ElementHandle,
        action: ElementAction,
    },
    /// `set` as a person does it, in drive mode (see `choose` and `fill`).
    SetByHand {
        on: Spot,
        value: &'a str,
    },
    /// `check` or `uncheck` on a box that reads otherwise: toggles, and a
    /// look at the box after each, until it is `checked` (see `state`).
    Check {
        on: Spot,
        checked: bool,
    },
    /// The element already is as the line asks: nothing is left to do.
    Already,
    /// A `window` line: a change of the session's own window (see `window`).
    Window(WindowChange),
    /// `open`: the kind of thing the line names. Nothing has looked yet
    /// whether it is there; the platform does, in drive mode and in
    /// background mode on the agent's own desktop.
    Open(OpenTarget),
    /// `close`: the windows it takes away (see `close`).
    Close(&'a Closing),
    /// `upload`: the file and the dialog that gets it (see `upload`).
    Upload(&'a super::upload::Uploading),
    /// A `clipboard` line (see `clipboard`).
    Clipboard(&'a Clip),
    Wait(Duration),
    /// A `confirm` line the person at the machine said yes to: nothing is
    /// left to do, and the batch goes on.
    Approved,
}

/// What a `hold` line presses, and on what.
#[derive(Debug)]
pub(super) enum Holds {
    Keys(Modifiers),
    /// `judged`: what has the keyboard.
    Key {
        key: Key,
        judged: Option<Element>,
    },
    Mouse {
        on: Place,
        button: Button,
    },
}
