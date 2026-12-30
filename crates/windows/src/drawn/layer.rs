//! What the window of a drawing holds, and how much of it shows now.
//!
//! While a question of any offhand has its turn to be shown (`dialog::asked`),
//! nothing of a drawing shows, and nothing new is drawn: a drawing holds what
//! an agent wrote, and the question is offhand's own. It is back once no
//! question has the turn, without what has had its time meanwhile. The turn is
//! one for every offhand of the session, so this holds for each of them and
//! for each session of one, whichever of them asks.
//!
//! The window looks every `LOOK`, and a question that is about to be shown
//! hides every window of a drawing itself (`hide_all`), so none shows beside
//! it until its own look.

use std::time::{Duration, Instant};

use offhand_core::platform::Drawing;

/// How often the window looks: for a question, and for the end of what goes by
/// itself.
pub(super) const LOOK: Duration = Duration::from_millis(50);

#[derive(Default)]
pub(super) struct Layer {
    /// What it was last given to draw, without what has had its time.
    drawing: Drawing,
    /// When what goes by itself of it is over.
    over: Option<Instant>,
    /// Whether a question had its turn at the last look.
    asked: bool,
}

impl Layer {
    fn shown(&self) -> Drawing {
        if self.asked {
            Drawing::default()
        } else {
            self.drawing.clone()
        }
    }

    /// Takes `drawing` in the place of the one before, at `now`, and gives
    /// what of it shows: nothing while a question is `asked`.
    pub(super) fn takes(&mut self, drawing: &Drawing, asked: bool, now: Instant) -> Drawing {
        let stays = drawing.brief.as_ref().map(|brief| brief.stays);
        self.over = stays.and_then(|stays| now.checked_add(stays));
        // With no end to wait for, what goes by itself is not shown at all.
        self.drawing = match self.over {
            Some(_) => drawing.clone(),
            None => drawing.left(Duration::MAX),
        };
        self.asked = asked;
        self.shown()
    }

    /// One look, at `now`: what shows from now on, where that is not what
    /// shows already. What has its time over while a question hides it
    /// changes nothing on the screen, and is not there after the question.
    pub(super) fn looks(&mut self, asked: bool, now: Instant) -> Option<Drawing> {
        let over = self.over.is_some_and(|over| now >= over);
        if over {
            self.over = None;
            self.drawing = self.drawing.left(Duration::MAX);
        }
        let turned = asked != self.asked;
        self.asked = asked;
        (turned || (over && !asked)).then(|| self.shown())
    }
}
