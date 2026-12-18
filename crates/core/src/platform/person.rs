//! The person's own mouse and keyboard, as a platform reports their use.

use std::time::Instant;

/// What core asks of a platform's watch for input that offhand did not
/// post.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonWatch {
    /// Begin a watch, in place of one that runs. `moves` says whether a
    /// move of the pointer with nothing pressed or turned counts as input.
    Start { moves: bool },
    /// Say what the running watch has seen so far.
    Look,
    /// End the watch.
    End,
}

/// What a running watch has seen. It holds two moments and nothing else of
/// what the person did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PersonInput {
    /// Since when the watch has looked: its start, or the end of the latest
    /// question `Platform::confirm` showed since then.
    pub since: Instant,
    /// The moment of the latest input since then that offhand did not
    /// post. None when there was none.
    pub latest: Option<Instant>,
}
