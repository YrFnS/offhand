//! The safety gate every action passes before it runs.

mod gate;
mod rules;

pub use gate::{Decision, check, types_character};
pub use rules::RiskRules;

#[cfg(test)]
mod gate_tests;
#[cfg(test)]
mod key_tests;
#[cfg(test)]
mod label_tests;
