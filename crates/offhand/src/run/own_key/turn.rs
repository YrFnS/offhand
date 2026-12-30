//! The endpoint as the loop's model: how one turn becomes a request, or a few,
//! and what is made of the answer. The requests themselves are `own_key`'s.

use std::time::Instant;

use offhand_core::brain::{Model, ModelError, Tokens, Turn};

use super::super::api::Asked;
use super::super::effort::Efforts;
use super::{Heard, Hears, OwnKey};

impl Model for OwnKey {
    /// One request, or some more on the first turn, for as long as the
    /// model refuses to think as little as it is asked to (see `effort`):
    /// `harness.reply_millis` is for all of them together. A picture the
    /// model refuses costs one more, without it, and is the last it is sent.
    fn reply(
        &mut self,
        turn: &Turn<'_>,
        stopped: &mut dyn FnMut() -> bool,
    ) -> Result<String, ModelError> {
        self.answer(turn, false, &mut |_| stopped())
    }

    /// The same requests, whose answer is asked for piece by piece.
    fn reply_in_parts(&mut self, turn: &Turn<'_>, heard: Hears<'_>) -> Result<String, ModelError> {
        self.answer(turn, true, heard)
    }

    fn takes_pictures(&self) -> bool {
        self.pictures
    }

    fn tokens(&mut self) -> Option<Tokens> {
        self.spent.take().flatten()
    }
}

impl OwnKey {
    /// The reply to `turn`, whole or as a `stream` whose texts go to `hears`.
    fn answer(
        &mut self,
        turn: &Turn<'_>,
        stream: bool,
        hears: Hears<'_>,
    ) -> Result<String, ModelError> {
        let late = Instant::now() + self.wait;
        let word = |efforts: &Efforts| efforts.word().map(str::to_owned);
        let tried = word(&self.efforts);
        let bare = Turn {
            picture: None,
            ..*turn
        };
        let (with, without) = (turn.message(), bare.message());
        let asked = |said, picture| Asked {
            rules: Some(turn.instructions),
            said,
            picture,
            stream,
            effort: None,
        };
        if let Some(picture) = turn.picture.filter(|_| self.pictures) {
            let heard = self.once(asked(&with, Some(&picture.base64)), late, hears);
            let heard = heard.inspect_err(|_| self.count(None))?;
            // What a service answers a request it cannot take. Which part of
            // it that was is known once the turn is taken without the picture.
            if !matches!(heard.status, 400 | 404 | 413 | 415 | 422) {
                _ = self.efforts.ask_again(heard.status);
                return self.read(&heard);
            }
        }
        let heard = self.ask(asked(&without, None), late, hears);
        let heard = heard.inspect_err(|_| self.count(None))?;
        let taken = matches!(heard.status, 200..=299) && tried == word(&self.efforts);
        self.pictures &= turn.picture.is_none() || !taken;
        self.read(&heard)
    }

    /// The reply in `heard`, whose tokens are counted where it names them
    /// (see `tokens`), whatever else it holds: one that is no reply cost
    /// them too.
    fn read(&mut self, heard: &Heard) -> Result<String, ModelError> {
        // An error is no reply, whatever it looks like, and is not counted.
        if matches!(heard.status, 200..=299) {
            self.count(self.api.tokens(&heard.body));
        }
        if let (200..=299, Some(reply)) = (heard.status, self.api.joined(&heard.body)) {
            return reply;
        }
        self.api.reply(heard.status, &heard.body, self.keyed())
    }

    /// Takes in what one more reply cost, or none where that is not known:
    /// it named none, or its request failed, which may have cost some all
    /// the same. The replies together then have none: a part of what they
    /// cost is not what they cost.
    fn count(&mut self, cost: Option<Tokens>) {
        self.spent = Some(match self.spent {
            None => cost,
            Some(spent) => spent.zip(cost).map(|(spent, cost)| spent.and(cost)),
        });
    }
}
