//! The process behind a window.

/// Who made the window that a handle names at one moment. An OS gives the
/// handle of a closed window to a new one, so of two windows that had one
/// handle this tells one from the other when two processes made them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MadeBy {
    /// No window has the handle.
    Gone,
    /// A window has it, and the OS does not say which process made it.
    Unknown,
    /// This process. An OS gives the id of one that ended to a new one too,
    /// so when it started, in the OS's own units, goes with it.
    Process { id: u32, started: u64 },
}
