//! The boundary between core and the per-OS platform crates.
//!
//! A platform crate reports OS facts and performs OS acts. Element
//! numbering, the safety gate and mode policy stay in core.

mod action;
mod ahead;
#[cfg(test)]
mod ahead_tests;
mod answer;
mod aside;
#[cfg(test)]
mod aside_tests;
mod capture;
mod clipboard;
mod drawing;
#[cfg(test)]
mod drawing_tests;
pub mod fake;
mod fake_person;
mod input;
mod interface;
mod kept;
#[cfg(test)]
mod kept_tests;
mod lacks;
mod listing;
mod made_by;
mod menu;
mod open;
#[cfg(test)]
pub(crate) mod open_address_tests;
#[cfg(test)]
mod open_program_tests;
#[cfg(test)]
mod open_tests;
mod person;
mod post;
mod rows;
#[cfg(test)]
mod rows_tests;
mod tree;
mod unread;
#[cfg(test)]
mod unread_tests;
mod window;
pub mod window_still;
#[cfg(test)]
mod window_still_tests;

pub use action::ElementAction;
pub use ahead::{Ahead, Holds};
pub use answer::Answer;
pub use aside::{Aside, Missed};
pub use capture::{CaptureTarget, Captured};
pub use clipboard::{Clipboard, Held};
pub use drawing::{At, Brief, Colour, Drawing, Form, Label, WIDEST, frame};
pub use input::{InputEvent, InputKey, Modifier};
pub use interface::Platform;
pub use kept::keep;
pub use listing::{App, Display};
pub use made_by::MadeBy;
pub use menu::Menu;
pub use open::{OpenTarget, Started, pick, pick_told};
pub use person::{PersonInput, PersonWatch};
pub use post::{DragPart, Posted};
pub use rows::LoadedRows;
pub use tree::{ElementHandle, RawElement};
pub use unread::{KEPT, ReadPresses, Unread};
pub use window::{Placed, Window, WindowHandle, WindowState};

use crate::error::{Error, ErrorCode};

/// `unsupported`, for a platform that cannot do `what`.
pub fn cannot<T>(what: &str) -> Result<T, Error> {
    let message = format!("this platform cannot {what}");
    Err(Error::new(ErrorCode::Unsupported, message))
}
