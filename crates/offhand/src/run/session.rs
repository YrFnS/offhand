//! One program of Claude Code for every turn of a run (`harness.session`).
//!
//! The program is started as `standby` starts one: it reads a turn as one line
//! of JSON, and a line of JSON closes each. Its standard input stays open, so
//! it waits for the next turn after that, with the turns before it still in its
//! session. It has none of the harness's tools, servers or settings, and keeps
//! no session on the disk (see `claude`).
//!
//! A new program takes its place when the rules changed, which are an
//! argument, when it ended by itself, after a reply that failed, and when it
//! closed a turn that nobody asked for: the next line that closes one could
//! then be the answer to an older window.

use std::process::Command;
use std::time::Duration;

use offhand_core::brain::ModelError;

use super::kept::{Asking, Kept};
use super::standby::{closing, line, reply_of};

#[derive(Debug, Default)]
pub(super) struct Session {
    /// The program that answered the last turn, and the rules it was given.
    held: Option<(String, Kept)>,
}

impl Session {
    /// The reply to `said` of a program that was given `rules`: the one that
    /// answered last, or else one that `start` makes. `wait` and `stopped` are
    /// those of `Started::ask`.
    pub(super) fn reply(
        &mut self,
        start: &dyn Fn() -> Command,
        rules: &str,
        said: &str,
        wait: Duration,
        stopped: &mut dyn FnMut() -> bool,
    ) -> Result<String, ModelError> {
        let closes = |line: &[u8]| closing(line).is_some();
        let good = |(given, program): &(String, Kept)| given == rules && program.waits(closes);
        let program = match self.held.take().filter(good) {
            Some((_, program)) => program,
            None => Kept::new(start())?,
        };
        program.say(line(said));
        let mut asking = Asking::new(wait, stopped);
        let printed = loop {
            // Until then nothing of what it prints is the reply.
            let line = program.line(&mut asking)?;
            if closes(&line) {
                break line;
            }
        };
        let reply = reply_of(&String::from_utf8_lossy(&printed))?;
        self.held = Some((rules.to_owned(), program));
        Ok(reply)
    }
}
