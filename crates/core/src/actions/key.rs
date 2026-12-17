//! Keys, modifiers and key combinations such as `ctrl+shift+t`.

use std::fmt;

use crate::error::{Error, ErrorCode};
use crate::text::{is_invisible, is_unprintable};

/// The modifier keys held during a click or key press.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    /// Command on macOS, the Windows key elsewhere.
    pub meta: bool,
}

impl Modifiers {
    pub const fn is_empty(self) -> bool {
        !(self.ctrl || self.shift || self.alt || self.meta)
    }

    /// Parses `ctrl` or `ctrl+shift`. None when a part is not a modifier.
    pub fn parse(text: &str) -> Option<Self> {
        let mut modifiers = Self::default();
        for part in text.split('+') {
            match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => modifiers.ctrl = true,
                "shift" => modifiers.shift = true,
                "alt" | "option" => modifiers.alt = true,
                "cmd" | "command" | "win" | "meta" | "super" => modifiers.meta = true,
                _ => return None,
            }
        }
        Some(modifiers)
    }

    /// Every modifier held in `self` or in `other`.
    #[must_use]
    pub const fn with(self, other: Self) -> Self {
        Self {
            ctrl: self.ctrl || other.ctrl,
            shift: self.shift || other.shift,
            alt: self.alt || other.alt,
            meta: self.meta || other.meta,
        }
    }
}

impl fmt::Display for Modifiers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names = [
            (self.ctrl, "ctrl"),
            (self.shift, "shift"),
            (self.alt, "alt"),
            (self.meta, "meta"),
        ];
        let held: Vec<&str> = names
            .iter()
            .filter(|(on, _)| *on)
            .map(|(_, name)| *name)
            .collect();
        f.write_str(&held.join("+"))
    }
}

/// A key that has a name instead of a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamedKey {
    Enter,
    Tab,
    Escape,
    Space,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    /// `f1` to `f24`.
    F(u8),
}

impl NamedKey {
    fn parse(text: &str) -> Option<Self> {
        let name = text.to_ascii_lowercase();
        let key = match name.as_str() {
            "enter" | "return" => Self::Enter,
            "tab" => Self::Tab,
            "esc" | "escape" => Self::Escape,
            "space" => Self::Space,
            "backspace" => Self::Backspace,
            "delete" | "del" => Self::Delete,
            "insert" => Self::Insert,
            "home" => Self::Home,
            "end" => Self::End,
            "pageup" => Self::PageUp,
            "pagedown" => Self::PageDown,
            "up" => Self::Up,
            "down" => Self::Down,
            "left" => Self::Left,
            "right" => Self::Right,
            other => {
                let number: u8 = other.strip_prefix('f')?.parse().ok()?;
                return (1..=24).contains(&number).then_some(Self::F(number));
            }
        };
        Some(key)
    }
}

impl fmt::Display for NamedKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Enter => "enter",
            Self::Tab => "tab",
            Self::Escape => "esc",
            Self::Space => "space",
            Self::Backspace => "backspace",
            Self::Delete => "delete",
            Self::Insert => "insert",
            Self::Home => "home",
            Self::End => "end",
            Self::PageUp => "pageup",
            Self::PageDown => "pagedown",
            Self::Up => "up",
            Self::Down => "down",
            Self::Left => "left",
            Self::Right => "right",
            Self::F(number) => return write!(f, "f{number}"),
        };
        f.write_str(name)
    }
}

/// One key: a character or a named key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// Stored in lower case, so `ctrl+T` and `ctrl+t` are the same key.
    Char(char),
    Named(NamedKey),
}

impl Key {
    fn parse(text: &str) -> Option<Self> {
        if let Some(named) = NamedKey::parse(text) {
            return Some(Self::Named(named));
        }
        // A bare `"` would start a string, so the key has a name.
        if text.eq_ignore_ascii_case("quote") {
            return Some(Self::Char('"'));
        }
        let mut chars = text.chars();
        let only = chars
            .next()
            .filter(|c| !is_unprintable(*c) && !is_invisible(*c))?;
        if chars.next().is_some() {
            return None;
        }
        let mut lower = only.to_lowercase();
        Some(Self::Char(match (lower.next(), lower.next()) {
            (Some(lower), None) => lower,
            _ => only,
        }))
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Char('"') => f.write_str("quote"),
            Self::Char(c) => write!(f, "{c}"),
            Self::Named(named) => named.fmt(f),
        }
    }
}

/// A key with the modifiers held while it is pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyCombo {
    pub modifiers: Modifiers,
    pub key: Key,
}

impl KeyCombo {
    /// Parses `t`, `enter`, `ctrl+shift+t` or `ctrl++`.
    pub fn parse(text: &str) -> Result<Self, Error> {
        let (held, key) = if text == "+" {
            ("", "+")
        } else if let Some(held) = text.strip_suffix("++") {
            (held, "+")
        } else {
            text.rsplit_once('+').unwrap_or(("", text))
        };
        let modifiers = if held.is_empty() {
            Modifiers::default()
        } else {
            Modifiers::parse(held)
                .ok_or_else(|| invalid(format!("unknown modifier in `{text}`")))?
        };
        let key = Key::parse(key).ok_or_else(|| invalid(format!("unknown key `{key}`")))?;
        Ok(Self { modifiers, key })
    }
}

impl fmt::Display for KeyCombo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.modifiers.is_empty() {
            write!(f, "{}+", self.modifiers)?;
        }
        self.key.fmt(f)
    }
}

/// A combination pressed one or more times, written `tab*3`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyPress {
    pub combo: KeyCombo,
    pub repeat: u16,
}

impl KeyPress {
    pub fn parse(text: &str) -> Result<Self, Error> {
        let (combo, repeat) = match text.rsplit_once('*') {
            Some((combo, count)) if !combo.is_empty() && !count.is_empty() => {
                let repeat = count
                    .parse::<u16>()
                    .ok()
                    .filter(|repeat| *repeat > 0)
                    .ok_or_else(|| invalid(format!("bad repeat count in `{text}`")))?;
                (combo, repeat)
            }
            Some(_) | None => (text, 1),
        };
        Ok(Self {
            combo: KeyCombo::parse(combo)?,
            repeat,
        })
    }
}

impl fmt::Display for KeyPress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.combo.fmt(f)?;
        if self.repeat > 1 {
            write!(f, "*{}", self.repeat)?;
        }
        Ok(())
    }
}

fn invalid(message: String) -> Error {
    Error::new(ErrorCode::InvalidCommand, message)
}
