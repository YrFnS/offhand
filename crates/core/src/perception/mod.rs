//! What offhand knows about the screen.

mod cut;
#[cfg(test)]
mod cut_tests;
mod element;
mod json_form;
mod mark;
mod numbers;
#[cfg(test)]
mod numbers_tests;
mod owned;
mod picture;
mod role;
mod screenshot;
mod since;
mod snapshot;
mod surfaces;
#[cfg(test)]
mod surfaces_tests;
mod table_form;
#[cfg(test)]
mod table_form_tests;
mod text_form;
mod unsearched;
mod view;
#[cfg(test)]
mod view_tests;
mod whole;
#[cfg(test)]
mod whole_tests;

pub use cut::BETWEEN_COLUMNS;
pub use element::{Bounds, Capabilities, Element, State};
pub use numbers::Numbered;
pub use picture::{Picture, base64};
pub use role::Role;
pub use screenshot::{Screenshot, Shown};
pub use since::after;
pub use snapshot::Snapshot;
pub use surfaces::{Surface, as_json as surfaces_json, named as surfaces_named};
pub(crate) use unsearched::Unsearched;
pub use view::{Filter, View};
pub use whole::Piece;
pub(crate) use whole::{grew, secret, text_of};
