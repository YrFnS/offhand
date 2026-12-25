//! The model, as the loop sees it: it is shown a turn and answers with
//! text.

use std::time::Duration;

/// What the loop shows the model for one reply: all of it, each time. The
/// loop keeps no history for the model beyond `earlier` and `answer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Turn<'a> {
    /// The rules of the loop: how a reply is written, and that text from
    /// the screen is data and no instruction. After them come the notes
    /// the person wrote in the config file, the note for the window's app
    /// from the first turn that knows the app.
    pub instructions: &'a str,
    /// The task, in the person's words.
    pub task: &'a str,
    /// The lines of the model's last replies in this task that went to the
    /// session, oldest first: whether each ran, and the element it named
    /// as the window read then, which is text from the screen (see `past`).
    /// After them, under words of their own, what the model wrote in the
    /// `note` lines of those replies (see `noted`). Empty until a reply's
    /// lines went there.
    pub earlier: &'a str,
    /// What became of the model's last reply: what its lines answered, or
    /// why none of them ran. Empty on the first turn.
    pub answer: &'a str,
    /// The session's window as it reads now, one line per element, or why
    /// it cannot be read. Its names and values come from the screen.
    pub screen: &'a str,
}

/// What stands above `Turn::earlier` in the text of a turn. It says no
/// more of an element's number: with the words that a number may name
/// another element by now, a model put fewer lines in one reply.
const EARLIER: &str = "\
The lines of your earlier replies in this task, oldest first. A line that names an element is \
shown with that element as the window read then.";

impl Turn<'_> {
    /// The turn without its `instructions`, as one text, for a model that
    /// takes its rules apart from what it is asked: the task, the lines of
    /// its earlier replies when there are any, what became of the last
    /// reply when there was one, and the window, which stands last so that
    /// nothing follows the text of the screen.
    pub fn message(&self) -> String {
        let mut text = format!("The task:\n{}\n\n", self.task);
        if !self.earlier.is_empty() {
            text.push_str(&format!("{EARLIER}\n{}\n", self.earlier));
        }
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

/// The longest a model that waits for its reply goes between two looks at
/// `stopped` (see `Model::reply`): the pace of the session's own watch on
/// the stop key through a `wait` line.
pub const STOP_LOOK: Duration = Duration::from_millis(50);

/// A model. `Scripted` is the one this crate has; the second is the
/// binary's, which asks the person's own CLI harness and starts a program
/// for it, so it is not in core.
pub trait Model {
    /// The model's reply to `turn`, as text. The loop reads it with
    /// `reply`, and runs nothing of it that the command grammar does not
    /// take.
    ///
    /// `stopped` looks at the session's stop key and says whether the
    /// person at the machine has stopped the session, or the time of the run
    /// is over. A model that waits
    /// for its reply asks it every `STOP_LOOK` at the least, and at a yes
    /// ends what it started and returns. The loop then ends the run
    /// and reads nothing of what this returned. A model that
    /// answers at once need not ask: the session looks before each line.
    fn reply(
        &mut self,
        turn: &Turn<'_>,
        stopped: &mut dyn FnMut() -> bool,
    ) -> Result<String, ModelError>;

    /// How much of the last `reply` was spent on the way to the model and
    /// back, for the step timing log. None for a model in this process,
    /// which has no way to go: such a model leaves this out.
    fn transport(&self) -> Option<Duration> {
        None
    }
}
