//! The safety gate every action passes before it runs.

mod gate;
mod rules;

pub use gate::{
    Decision, check, follows_a_mover, moves_keyboard, types_after_a_mover, types_character,
};
pub(crate) use rules::NameWords;
pub use rules::RiskRules;

#[cfg(test)]
mod gate_tests;
#[cfg(test)]
mod key_tests;
#[cfg(test)]
mod label_tests;
#[cfg(test)]
mod words_tests;
