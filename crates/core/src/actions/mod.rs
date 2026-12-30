//! The command grammar: one command per line.

mod command;
mod display;
mod hold;
mod key;
mod lex;
mod name;
mod parse;
mod shape;
#[cfg(test)]
mod shape_tests;

pub use command::{
    Button, Clip, Command, Direction, StateVerb, Target, WINDOW_SIDE_LEAST, WindowChange,
};
pub use hold::{Hold, Release};
pub use key::{Key, KeyCombo, KeyPress, Modifiers, NamedKey};
pub use name::{Name, NamedLine};
// For the reply of offhand's own loop, whose `done` line is no command.
pub(crate) use lex::{Token, lex};
pub use parse::{parse_batch, parse_line};
pub use shape::{Place, Shape, ShapeKind};

#[cfg(test)]
mod key_tests;
#[cfg(test)]
mod lex_tests;
