//! The safety gate every action passes before it runs.

mod card;
mod gate;
mod rules;

pub(crate) use card::{called_password, only_a_number, secret_field, takes_card_details};
pub(crate) use gate::clears;
pub use gate::{
    Decision, activates, check, closes, copies, follows_a_mover, moves_keyboard, pastes,
    takes_spaces, types_after_a_mover, types_character, uploads,
};
pub(crate) use rules::NameWords;
pub use rules::RiskRules;

#[cfg(test)]
pub(crate) use card::CARD;

#[cfg(test)]
mod gate_tests;
#[cfg(test)]
mod key_tests;
#[cfg(test)]
mod label_tests;
#[cfg(test)]
mod named_tests;
#[cfg(test)]
mod words_tests;
