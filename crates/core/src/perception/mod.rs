//! What offhand knows about the screen.

mod element;
mod json_form;
mod mark;
mod owned;
mod picture;
mod role;
mod screenshot;
mod since;
mod snapshot;
mod text_form;
mod view;
#[cfg(test)]
mod view_tests;

pub use element::{Bounds, Capabilities, Element, State};
pub use picture::{Picture, base64};
pub use role::Role;
pub use screenshot::{Screenshot, Shown};
pub use since::after;
pub use snapshot::Snapshot;
pub use view::{Filter, View};
