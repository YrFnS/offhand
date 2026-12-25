//! How much a model is asked to think before it answers: the least it
//! accepts of `harness.efforts`. A model that thinks at length before each
//! small step makes a run slow and costly.
//!
//! Which words a model takes is known to its service alone, and a service
//! refuses a request that holds one it does not take. So the first turn of
//! a run asks with the first word of the list, with the next after each
//! refusal, and with none after the last. What was accepted then is what
//! every later turn asks with, and a refusal after that is one of the turn
//! and not of the word.

/// The words of one run and which of them its model takes.
pub(super) struct Efforts {
    words: Vec<String>,
    /// How many of them, from the first, the model has refused.
    refused: usize,
    /// Whether a request was accepted, so that nothing more is tried.
    settled: bool,
}

impl Efforts {
    pub fn new(words: &[String]) -> Self {
        Self {
            words: words.to_vec(),
            refused: 0,
            settled: false,
        }
    }

    /// The word the next request asks with. None: it asks with none, and
    /// the model thinks as much as its service has it think.
    pub fn word(&self) -> Option<&str> {
        self.words.get(self.refused).map(String::as_str)
    }

    /// Takes in the status a request that asked with `word` was answered
    /// with, and says whether to ask the same turn again with the next one:
    /// the service refused the request, and may have for the word.
    pub fn ask_again(&mut self, status: u16) -> bool {
        self.settled |= matches!(status, 200..=299);
        let again = !self.settled && self.word().is_some() && matches!(status, 400 | 422);
        self.refused += usize::from(again);
        again
    }
}
