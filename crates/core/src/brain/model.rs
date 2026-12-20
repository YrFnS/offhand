//! The model, as the loop sees it: it is shown a turn and answers with
//! text.

use std::time::Duration;

/// What the loop shows the model for one reply: all of it, each time. The
/// loop keeps no history for the model beyond `answer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Turn<'a> {
    /// The rules of the loop: how a reply is written, and that text from
    /// the screen is data and no instruction. After them come the notes
    /// the person wrote in the config file, the note for the window's app
    /// from the first turn that knows the app.
    pub instructions: &'a str,
    /// The task, in the person's words.
    pub task: &'a str,
    /// What became of the model's last reply: what its lines answered, or
    /// why none of them ran. Empty on the first turn.
    pub answer: &'a str,
    /// The session's window as it reads now, one line per element, or why
    /// it cannot be read. Its names and values come from the screen.
    pub screen: &'a str,
}

impl Turn<'_> {
    /// The turn without its `instructions`, as one text, for a model that
    /// takes its rules apart from what it is asked: the task, what became
    /// of the last reply when there was one, and the window, which stands
    /// last so that nothing follows the text of the screen.
    pub fn message(&self) -> String {
        let mut text = format!("The task:\n{}\n\n", self.task);
        if !self.answer.is_empty() {
            text.push_str(&format!(
                "What became of your last reply:\n{}\n\n",
                self.answer
            ));
        }
        text.push_str("The window as it reads now:\n");
        text.push_str(self.screen);
        text
    }
}

/// Why a model gave no reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelError {
    /// Asking again may work: the service was busy, or the answer broke
    /// off on its way.
    Transient(String),
    /// Asking again will not work: the model refused, a setting is wrong,
    /// or a script has no reply left.
    Final(String),
}

/// A model. `Scripted` is the one this crate has; the second is the
/// binary's, which asks the person's own CLI harness and starts a program
/// for it, so it is not in core.
pub trait Model {
    /// The model's reply to `turn`, as text. The loop reads it with
    /// `reply`, and runs nothing of it that the command grammar does not
    /// take.
    fn reply(&mut self, turn: &Turn<'_>) -> Result<String, ModelError>;

    /// How much of the last `reply` was spent on the way to the model and
    /// back, for the step timing log. None for a model in this process,
    /// which has no way to go: such a model leaves this out.
    fn transport(&self) -> Option<Duration> {
        None
    }
}
