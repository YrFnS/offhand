//! The command grammar: one command per line.

mod command;
mod display;
mod key;
mod lex;
mod parse;

pub use command::{Button, Command, Direction, StateVerb, Target};
pub use key::{Key, KeyCombo, KeyPress, Modifiers, NamedKey};
pub use parse::{parse_batch, parse_line};

#[cfg(test)]
mod key_tests;
#[cfg(test)]
mod lex_tests;
