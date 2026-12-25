//! The person's own mouse and keyboard, as a platform reports their use.

use std::time::Instant;

/// What core asks of a platform's watch for input that offhand did not
/// post (`Platform::person_input`).
///
/// `Start` begins a watch and `End` ends it; `Look` changes nothing.
/// Each returns what the watch that runs after the call has seen, and
/// None when none runs. A press of a key or a button and a turn of the
/// wheel count as input, and a move of the pointer when `Start` says
/// so. A release does not: its press was counted, or was made before
/// the watch looked. What `input` posts is never reported, nor a click the
/// system makes itself for a press `act` asks it for. Neither is what the
/// person does while `confirm` shows them a question, which is their answer
/// to it: when `confirm` returns, a running watch has forgotten what it
/// saw, and looks from that moment.
///
/// The watch keeps the moment of the latest such input and nothing
/// else: never which key, where the pointer was or what was typed. It
/// holds back or changes nothing of what the person does.
///
/// A platform that cannot tell its own input from the person's returns None
/// from `Start` too, and core then pauses for nobody. One that can, and whose
/// watch does not start or no longer runs, fails with `io`.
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

/// What a running watch has seen. Of what the person did it
/// holds two moments and nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PersonInput {
    /// Since when the watch has looked: its start, or the end of the latest
    /// question `Platform::confirm` showed since then.
    pub since: Instant,
    /// The moment of the latest input since then that offhand did not
    /// post. None when there was none.
    pub latest: Option<Instant>,
    /// Whether the watch missed input offhand posted since its start, so
    /// that it would miss the person's too.
    pub blind: bool,
}
