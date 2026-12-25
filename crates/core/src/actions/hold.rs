//! What a `hold` line keeps down and a `release` line lets go of.

use std::fmt;

use super::command::{Button, Target};
use super::key::{Key, KeyCombo, KeyPress, Modifiers};
use crate::error::{Error, ErrorCode};

/// What a `hold` line keeps down until a `release` line, or until the batch
/// ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    /// `ctrl` or `ctrl+shift`.
    Keys(Modifiers),
    /// `w` or `space`. The modifiers are the ones that other lines hold down
    /// by then: a session fills them in, and no line gives them.
    Key(KeyCombo),
    /// `mouse #3` or `mouse 640,400 right`: a button, pressed there.
    Mouse { target: Target, button: Button },
}

/// What a `release` line lets go of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Release {
    /// Nothing named: everything that is held.
    All,
    Keys(Modifiers),
    Key(Key),
    Mouse,
}

/// The keys that `word` names: modifiers alone, or one other key.
enum Keys {
    Modifiers(Modifiers),
    Key(Key),
}

impl Keys {
    fn parse(word: &str) -> Result<Self, Error> {
        if let Some(modifiers) = Modifiers::parse(word) {
            return if modifiers.meta {
                Err(invalid(
                    "the system takes the Windows or Command key for itself, so no line holds \
                     it; use a `key` line such as `key win+e`",
                ))
            } else {
                Ok(Self::Modifiers(modifiers))
            };
        }
        let press = KeyPress::parse(word)?;
        if press.repeat > 1 || !press.combo.modifiers.is_empty() {
            return Err(invalid(&format!(
                "`{word}` is more than one key; hold ctrl, shift and alt with one line and any \
                 other key with a line of its own"
            )));
        }
        Ok(Self::Key(press.combo.key))
    }
}

/// `word` as what a `hold` line without a target keeps down.
pub(super) fn hold(word: &str) -> Result<Hold, Error> {
    Ok(match Keys::parse(word)? {
        Keys::Modifiers(modifiers) => Hold::Keys(modifiers),
        Keys::Key(key) => Hold::Key(KeyCombo {
            modifiers: Modifiers::default(),
            key,
        }),
    })
}

/// `word`, which follows `release`, if any does.
pub(super) fn release(word: Option<&str>) -> Result<Release, Error> {
    Ok(match word {
        None => Release::All,
        Some("mouse") => Release::Mouse,
        Some(word) => match Keys::parse(word)? {
            Keys::Modifiers(modifiers) => Release::Keys(modifiers),
            Keys::Key(key) => Release::Key(key),
        },
    })
}

impl fmt::Display for Release {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::All => f.write_str("release"),
            Self::Keys(modifiers) => write!(f, "release {modifiers}"),
            Self::Key(key) => write!(f, "release {key}"),
            Self::Mouse => f.write_str("release mouse"),
        }
    }
}

fn invalid(message: &str) -> Error {
    Error::new(ErrorCode::InvalidCommand, message)
}
