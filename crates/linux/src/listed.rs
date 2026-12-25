//! Who each listed window was. The X server gives the id of a closed
//! window to a new one, of any program, so an id alone does not say which
//! window it names; the id together with the process behind the window
//! does.

use offhand_core::platform::MadeBy;

/// The process behind a window. Linux gives the id of a process that ended
/// to a new one too, so the time the process started is kept beside it:
/// the two together name one process and no later one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Owner {
    pub(crate) process: u32,
    /// When the process started, in the kernel's clock ticks since boot.
    pub(crate) started: u64,
}

/// What X11 and `/proc` say, at one moment, of the window an id names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Seen {
    /// No window has the id.
    Gone,
    /// A window has it, and nothing says which process is behind it: the
    /// window names none, or `/proc` does not show the one it names.
    Unknown,
    /// A window has it, and this process is behind it.
    Owned(Owner),
}

impl From<Seen> for MadeBy {
    fn from(seen: Seen) -> Self {
        match seen {
            Seen::Gone => Self::Gone,
            Seen::Unknown => Self::Unknown,
            Seen::Owned(Owner { process, started }) => Self::Process {
                id: process,
                started,
            },
        }
    }
}

/// Whether an id still names the window it was listed for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verdict {
    Same,
    /// It names no window, one that was never listed, or one of another
    /// process.
    Gone,
    /// Nothing says which process is behind the window that has the id now.
    Unknown,
}

/// `listed` is the process behind the window when it was listed, or None
/// for an id that the latest listing did not give out; `now` is what is
/// seen of the id.
pub(crate) fn judge(listed: Option<Owner>, now: Seen) -> Verdict {
    match now {
        Seen::Gone => Verdict::Gone,
        Seen::Unknown => Verdict::Unknown,
        Seen::Owned(owner) if listed == Some(owner) => Verdict::Same,
        Seen::Owned(_) => Verdict::Gone,
    }
}

/// True when both are of a process that is known, and it is one process.
pub(crate) fn same_maker(one: Seen, other: Seen) -> bool {
    matches!((one, other), (Seen::Owned(one), Seen::Owned(other)) if one == other)
}
