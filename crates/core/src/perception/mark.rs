//! The mark of a snapshot: a short value two processes can compare to learn
//! whether they read the same window the same way.
//!
//! A ref such as `#12` means the twelfth element of one reading. The mark
//! is made from what a ref rests on and nothing else: the window that was
//! read, the process that made it, and every element's id, role and name,
//! which is also what the session compares when it reads an element again
//! before acting on it.
//! Focus, state, bounds and values are left out: they change while every
//! ref still names the same element, and a value can hold what a person
//! typed.

use super::snapshot::Snapshot;
use crate::platform::{MadeBy, WindowHandle};

/// FNV-1a, 64 bits. Written out here because the mark is printed and
/// compared across runs and releases, and std's hasher promises neither.
const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

/// A byte no UTF-8 text holds, so it ends a role or a name unmistakably.
const END: u8 = 0xff;

impl Snapshot {
    /// Sixteen hex digits that are the same for two snapshots exactly when
    /// both were read from `window`, one process `made` that window for both,
    /// and their elements have the same ids, roles and names (short of a hash
    /// collision; the session checks each element it acts on anyway). The
    /// whole snapshot is marked, whatever a filter or the size cap prints.
    /// The bytes hashed are the handle's eight, lowest first, where the OS
    /// says who made the window that process's id and start, lowest first
    /// too, then each element's id, lowest byte first, its role and its name.
    pub fn mark(&self, window: WindowHandle, made: MadeBy) -> String {
        let mut hash = OFFSET;
        let mut feed = |bytes: &[u8]| {
            for byte in bytes {
                hash = (hash ^ u64::from(*byte)).wrapping_mul(PRIME);
            }
        };
        feed(&window.0.to_le_bytes());
        // Out of reach: a later window of the same process with the handle
        // and the elements of one that closed.
        match made {
            MadeBy::Process { id, started } => {
                feed(&id.to_le_bytes());
                feed(&started.to_le_bytes());
            }
            MadeBy::Unknown | MadeBy::Gone => {}
        }
        for element in self.elements() {
            feed(&element.id.to_le_bytes());
            feed(element.role.word().as_bytes());
            feed(&[END]);
            feed(element.name.as_bytes());
            feed(&[END]);
        }
        format!("{hash:016x}")
    }
}
