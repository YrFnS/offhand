//! The session and executor: parsed commands become platform calls.
//!
//! A line takes one path: `admit` checks it (the safety gate included) and
//! returns a `Step`, and only a `Step` reaches the code that calls the
//! platform.

mod admit;
mod background;
mod batch;
mod drive;
mod held;

pub use batch::{BatchResult, Session, Stop};

#[cfg(test)]
mod admit_tests;
#[cfg(test)]
mod background_tests;
#[cfg(test)]
mod batch_tests;
#[cfg(test)]
mod drive_tests;
#[cfg(test)]
mod fixtures;
#[cfg(test)]
mod focus_tests;
#[cfg(test)]
mod held_tests;
