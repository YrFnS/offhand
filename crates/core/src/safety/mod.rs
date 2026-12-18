//! The safety gate every action passes before it runs.

mod gate;
mod rules;

pub use gate::{Decision, check};
pub use rules::RiskRules;

#[cfg(test)]
mod gate_tests;
#[cfg(test)]
mod label_tests;
