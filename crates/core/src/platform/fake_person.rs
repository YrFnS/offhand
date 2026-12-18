//! The person at the fake desktop, and the watch for their own input.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::person::{PersonInput, PersonWatch};
use crate::error::Error;

/// What a test scripts of the person's own mouse and keyboard, and what
/// the fake's watch for it was asked. Nobody touches either unless a test
/// says so.
#[derive(Debug, Default)]
pub struct FakePerson {
    /// What the running watch has seen. None while none runs.
    seen: Option<PersonInput>,
    /// The input still to come: how many looks see nothing first, and how
    /// long after the watch began to look each is stamped.
    script: VecDeque<(usize, Duration)>,
    /// Every `Start` and `End` the watch was asked, oldest first.
    asked: Vec<PersonWatch>,
    /// How many calls go through before the one that fails, and its error.
    failure: Option<(usize, Error)>,
    /// Set when this desktop cannot tell offhand's input from the person's.
    blind: bool,
}

impl FakePerson {
    /// Scripts one use of the mouse or the keyboard: `looks` looks of a
    /// running watch see nothing new, and the one after them reports input
    /// stamped `at` after `PersonInput::since`. Uses happen in the order
    /// they were scripted, each counting its looks from the one before.
    pub fn acts_after(&mut self, looks: usize, at: Duration) {
        self.script.push_back((looks, at));
    }

    /// Every `Start` and `End` the watch was asked, oldest first. A look
    /// is not listed.
    pub fn asked(&self) -> &[PersonWatch] {
        &self.asked
    }

    /// Lets the next `calls` calls to `Platform::person_input` through,
    /// then makes the one after them fail with `error` and do nothing else.
    pub fn fail_after(&mut self, calls: usize, error: Error) {
        self.failure = Some((calls, error));
    }

    /// Makes this a desktop that cannot tell offhand's input from the
    /// person's: no watch starts, as with the body `Platform` gives.
    pub const fn cannot_tell(&mut self) {
        self.blind = true;
    }

    /// The person answered a question: a running watch forgets what it saw
    /// and looks from now.
    pub(super) fn answered(&mut self) {
        if let Some(seen) = &mut self.seen {
            *seen = PersonInput {
                since: Instant::now(),
                latest: None,
            };
        }
    }

    pub(super) fn input(&mut self, watch: PersonWatch) -> Result<Option<PersonInput>, Error> {
        match self.failure.take() {
            Some((0, error)) => return Err(error),
            Some((calls, error)) => self.failure = Some((calls - 1, error)),
            None => {}
        }
        if self.blind {
            return Ok(None);
        }
        match watch {
            PersonWatch::Start { .. } => {
                self.asked.push(watch);
                self.seen = Some(PersonInput {
                    since: Instant::now(),
                    latest: None,
                });
            }
            PersonWatch::End => {
                self.asked.push(watch);
                self.seen = None;
            }
            PersonWatch::Look => {
                if let (Some(seen), Some((looks, at))) = (&mut self.seen, self.script.front_mut()) {
                    if *looks == 0 {
                        seen.latest = Some(seen.since + *at);
                        self.script.pop_front();
                    } else {
                        *looks -= 1;
                    }
                }
            }
        }
        Ok(self.seen)
    }
}
