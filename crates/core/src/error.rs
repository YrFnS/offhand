//! The one error type, with codes that are part of the output contract.

use std::fmt;

use crate::text::shorten;

/// The longest message an error carries, so echoed input cannot flood output.
const MESSAGE_CHARS: usize = 500;

/// Stable error codes. Renaming one is a breaking change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    InvalidArgs,
    InvalidCommand,
    InvalidConfig,
    Io,
    /// A person at the machine must approve the action first.
    NeedsConfirm,
    /// Background mode cannot do the action; drive mode can.
    NeedsDrive,
    /// The OS has not granted accessibility or input permission.
    PermissionMissing,
    /// The action may not run on its target as the target is now.
    Refused,
    /// A handle or ref no longer names a window or element.
    StaleRef,
    Unsupported,
}

impl ErrorCode {
    /// The code as it appears in JSON output.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InvalidArgs => "invalid_args",
            Self::InvalidCommand => "invalid_command",
            Self::InvalidConfig => "invalid_config",
            Self::Io => "io",
            Self::NeedsConfirm => "needs_confirm",
            Self::NeedsDrive => "needs_drive",
            Self::PermissionMissing => "permission_missing",
            Self::Refused => "refused",
            Self::StaleRef => "stale_ref",
            Self::Unsupported => "unsupported",
        }
    }
}

/// An error with a stable code and a message for a person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub code: ErrorCode,
    pub message: String,
}

impl Error {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: shorten(&message.into(), MESSAGE_CHARS),
        }
    }

    /// The same error with `context` in front of its message.
    #[must_use]
    pub fn context(self, context: impl fmt::Display) -> Self {
        Self::new(self.code, format!("{context}: {}", self.message))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}
