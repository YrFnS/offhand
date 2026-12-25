//! Who each listed window was. Windows gives the handle of a closed window
//! to a new one, of any program, so a handle alone does not say which
//! window it names; the handle together with the process that made the
//! window does.

use std::collections::HashMap;

use offhand_core::platform::MadeBy;

/// The process that made a window. Windows gives the id of a process that
/// ended to a new one too, so the time the process started is kept beside
/// it: the two together name one process and no later one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Owner {
    pub(crate) process: u32,
    /// When the process started, in the units Windows counts time in.
    pub(crate) started: u64,
}

/// What Windows says, at one moment, of the window a handle names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Seen {
    /// No window has the handle.
    Gone,
    /// A window has it, and Windows will not open the process that made it.
    Unopened,
    /// A window has it, and this process made it.
    Owned(Owner),
}

impl From<Seen> for MadeBy {
    fn from(seen: Seen) -> Self {
        match seen {
            Seen::Gone => Self::Gone,
            Seen::Unopened => Self::Unknown,
            Seen::Owned(Owner { process, started }) => Self::Process {
                id: process,
                started,
            },
        }
    }
}

/// Whether a handle still names the window it was listed for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verdict {
    Same,
    /// It names no window, one that was never listed, or one that another
    /// process made.
    Gone,
    /// Windows will not say who made the window that has the handle now.
    Unknown,
}

/// `listed` is who made the window when it was listed, or None for a handle
/// that no listing gave out; `now` is what Windows says of the handle.
pub(crate) fn judge(listed: Option<Owner>, now: Seen) -> Verdict {
    match now {
        Seen::Gone => Verdict::Gone,
        Seen::Unopened => Verdict::Unknown,
        Seen::Owned(owner) if listed == Some(owner) => Verdict::Same,
        Seen::Owned(_) => Verdict::Gone,
    }
}

/// The owner of each window a listing gave a handle out for.
#[derive(Default)]
pub(crate) struct Listed {
    owners: HashMap<u64, Owner>,
}

impl Listed {
    /// Takes in a new listing, `listed`, by handle. It is the truth from
    /// here on, so a handle in it names the window listed now, whatever it
    /// named before.
    ///
    /// A window of an earlier listing that this one leaves out, as a
    /// listing leaves out a window on another virtual desktop, is kept
    /// while `now` says it is still there, so its handle works when it is
    /// back. Every other entry leaves, so no more are held than there are
    /// windows open.
    pub(crate) fn relist(
        &mut self,
        listed: impl IntoIterator<Item = (u64, Owner)>,
        now: impl Fn(u64) -> Seen,
    ) {
        let mut owners: HashMap<u64, Owner> = listed.into_iter().collect();
        for (handle, owner) in self.owners.drain() {
            if !owners.contains_key(&handle) && judge(Some(owner), now(handle)) == Verdict::Same {
                owners.insert(handle, owner);
            }
        }
        self.owners = owners;
    }

    /// Whether `handle` still names the window it was listed for, when
    /// Windows says `now` of it.
    pub(crate) fn judge(&self, handle: u64, now: Seen) -> Verdict {
        judge(self.owners.get(&handle).copied(), now)
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.owners.len()
    }
}
