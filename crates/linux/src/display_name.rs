//! What `DISPLAY` names. offhand reads it itself, and takes only a display
//! of this computer: a name with a host in it is one to reach over the
//! network, which offhand never opens.

use std::path::PathBuf;

/// A display of this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Named {
    pub(crate) number: u16,
    /// Which of its screens, from 0.
    pub(crate) screen: usize,
}

impl Named {
    /// The file an X server listens at for this display.
    pub(crate) fn door(self) -> PathBuf {
        PathBuf::from(format!("/tmp/.X11-unix/X{}", self.number))
    }
}

/// Why a name is not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unnamed {
    /// It names a host.
    Host,
    /// It is not written as a display is.
    Unreadable,
}

/// Reads `:7`, `:7.1` and the same after `unix`, the host name that has
/// always meant this computer's own files. Whatever else stands before the
/// last colon is a host, `localhost` and an address of this computer too:
/// those are reached over TCP.
pub(crate) fn parse(display: &str) -> Result<Named, Unnamed> {
    let (host, display) = display.rsplit_once(':').ok_or(Unnamed::Unreadable)?;
    if !(host.is_empty() || host == "unix") {
        return Err(Unnamed::Host);
    }
    let (number, screen) = display.split_once('.').unwrap_or((display, "0"));
    // Digits alone: a parse would take a sign too.
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    if !(digits(number) && digits(screen)) {
        return Err(Unnamed::Unreadable);
    }
    match (number.parse(), screen.parse()) {
        (Ok(number), Ok(screen)) => Ok(Named { number, screen }),
        (Err(_), _) | (_, Err(_)) => Err(Unnamed::Unreadable),
    }
}
