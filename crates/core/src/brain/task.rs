//! One task: look at the window, ask the model, run the lines of its
//! reply through the session, and look again, until the task ends.
//!
//! A step is one reply of the model. Before each, the loop reads the
//! session's window, and the model is shown the task, the lines of its
//! last replies (see `past`), what it wrote down in their `note` lines
//! (see `noted`), what became of its last reply, and that reading. The
//! lines of a reply run as one batch of the session, in the session's
//! mode, so each passes the safety gate. A note goes to no session, and
//! nothing below reads one: the same lines beside another note are the
//! same lines.
//!
//! What ends a task:
//!
//! - `done`, once a fresh look agrees. The model says `done` of the window
//!   it was shown. The loop then reads the window again: when it reads the
//!   same, the task ends. When it reads otherwise, the model said `done`
//!   of a window that is no more: it is shown the new reading, told so,
//!   and the task goes on until it says `done` of a window that holds.
//!   A look that could not read the window agrees with nothing: when the
//!   window could not be read as the model said `done`, or on the look
//!   after, the model is told so and the task goes on. So while no window
//!   can be read, only `fail` or a limit ends the task.
//! - `fail`, at once.
//! - `run.max_steps` replies, whatever became of each.
//! - `run.no_progress_turns` turns in a row without progress. A turn made
//!   progress when the window reads otherwise after it than before it, or
//!   when a line of its reply ran and the model had not sent the same
//!   lines before of the window as it reads. So lines that ran and changed
//!   nothing are progress once: the model is told that the window reads
//!   as before, and when it sends them again, not to. In a dry run a line
//!   that passed every check counts as run, and none as sent before,
//!   since nothing there ever changes the window.
//! - More than `run.ask_again` replies in a row that the format does not
//!   take. Such a reply runs nothing and the model is told why.
//! - A line that waits for the person's yes and did not get it
//!   (`needs_confirm`). The model is not asked again, so it cannot put the
//!   same question to the person a second time. In a dry run nobody is
//!   asked, and the run ends where a real one would ask.
//! - The person's stop, and in drive and auto mode a pause by their own
//!   mouse or keyboard, which ends the run as it ends a batch. The loop
//!   lifts neither. A model that waits for its reply is lent a look at the stop
//!   key (see `Model::reply`), and a reply that comes after a stop is not
//!   read.
//! - A model that gives no reply.
//!
//! Every other answer of a batch (`refused`, `needs_drive`, `stale_ref`
//! and the rest) is told to the model, and the task goes on.

use super::look::look;
use super::model::{Model, ModelError, Turn};
use super::noted::Noted;
use super::past::{self, Past};
use super::reply::{self, Reply};
use super::timing::{Ended, Timing};
use super::words;
use crate::actions::Command;
use crate::config::{Limits, Run};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::Platform;
use crate::session::{BatchResult, ChooseWindow, Session};

/// A task and the settings that bound it.
#[derive(Debug, Clone, Copy)]
pub struct Task<'a> {
    /// The task, in the person's words.
    pub words: &'a str,
    pub run: &'a Run,
    /// The session's own limits: how much of a window a look prints, and
    /// how many lines one reply may hold.
    pub limits: &'a Limits,
    /// The app of the window the session had before the task started, as
    /// the platform lists it. None for a session with no window yet: it
    /// learns the app of the window `run` is given.
    pub app: Option<&'a str>,
}

/// One reply of the model, and what became of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// The reply, as the model gave it.
    pub said: String,
    pub took: Took,
    /// How long each part of the step took.
    pub timing: Timing,
}

/// What became of a reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Took {
    /// Nothing ran, for this reason, which the model was told.
    Nothing(String),
    /// Its lines went to the session as one batch, which answered.
    Lines {
        lines: Vec<Command>,
        answer: Result<BatchResult, Error>,
    },
    /// It said `done` for this reason, and what the fresh look found.
    Done { reason: String, check: Check },
    /// It said `fail` for this reason.
    Fail(String),
}

/// What the look after a `done` found, held against the look the model
/// said it of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    /// Both read the window, and it read the same: the task is done.
    Same,
    /// Both read the window, and it read otherwise: `done` was said of a
    /// window that is no more.
    Changed,
    /// One of the two could not read the window, so nothing holds `done`.
    Unread,
}

/// Why a task ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// The model said `done`, with this reason, of a window that read the
    /// same on a fresh look.
    Done(String),
    /// The model said `fail`, with this reason.
    Failed(String),
    /// It took the replies `run.max_steps` allows.
    Steps,
    /// `run.no_progress_turns` turns in a row made no progress.
    NoProgress,
    /// More replies in a row than `run.ask_again` allows ran nothing.
    NoCommand,
    /// A line waited for the person's yes and did not get it: what the
    /// session answered for that line.
    NeedsConfirm(String),
    /// The person at the machine stopped the session.
    Stopped,
    /// The person's own mouse or keyboard paused the session.
    Paused,
    /// The model gave no reply.
    Model(ModelError),
}

/// The reply before the look that is being taken.
enum Last {
    /// `done`, for this reason; `said` is the whole reply, and `timing`
    /// what its step took up to the reply.
    Claim {
        said: String,
        reason: String,
        timing: Timing,
    },
    /// Lines: whether one of them ran, whether the model had sent the same
    /// lines before of the window as it read then, and the lines as `past`
    /// lists them.
    Lines {
        ran: bool,
        again: bool,
        sent: String,
    },
}

/// Works on `task` until it ends, and says why it ended. Each reply is
/// handed to `told` when what became of it is known. Each part of a step
/// is timed on the session's clock (see `Timing`).
///
/// `session` is lent as its caller made it: its mode, its desktop, its
/// rules and its limits are what they were, and stay so. While it has no
/// window, `window` is asked for one of those there are before each look,
/// and the session takes the first it gives. It is asked too which window
/// an `open` line brought (see `run_opening`).
///
/// The model is shown offhand's rules with each turn, and after them the
/// person's notes of `run`: the instructions for every task, and the note
/// for the app of the session's window once the loop knows it. The loop
/// reads nothing else of them: no note reaches the session, the gate, a
/// limit or what ends the task.
pub fn run(
    task: &Task<'_>,
    session: &mut Session,
    platform: &mut dyn Platform,
    model: &mut dyn Model,
    window: &mut ChooseWindow<'_>,
    told: &mut dyn FnMut(Step),
) -> Ended {
    // What the model is told of its last reply, and the window it was
    // shown then.
    let (mut answer, mut shown) = (String::new(), None);
    let mut app = task.app.map(str::to_owned);
    let mut last = None;
    // The number of the session's current snapshot.
    let mut number = 0;
    let (mut steps, mut idle, mut unusable) = (0, 0, 0);
    // The lines of each reply since the window last read otherwise.
    let mut tried: Vec<Vec<Command>> = Vec::new();
    let (mut past, mut noted) = (Past::default(), Noted::default());
    loop {
        let looked = session.now();
        let screen = look(
            session,
            platform,
            window,
            task.limits,
            &mut number,
            &mut app,
            matches!(last, Some(Last::Lines { ran: true, .. })),
        );
        let observe = session.now().saturating_sub(looked);
        // How a task ends after this look, which no step uses.
        let ended = |end| Ended {
            end,
            last_look: Some(observe),
        };
        let changed = shown.as_ref() != Some(&screen);
        if changed {
            tried.clear();
        }
        match last.take() {
            None => {}
            Some(Last::Claim {
                said,
                reason,
                timing,
            }) => {
                let check = screen.check(shown.as_ref());
                let took = Took::Done {
                    reason: reason.clone(),
                    check,
                };
                told(Step { said, took, timing });
                answer = match check {
                    Check::Same => return ended(End::Done(reason)),
                    Check::Changed => words::changed_since(&reason),
                    Check::Unread => words::unread_since(&reason),
                };
                idle = if changed { 0 } else { idle + 1 };
            }
            Some(Last::Lines { ran, again, sent }) => {
                past.add(steps, changed, &sent);
                if ran && !changed {
                    answer.push_str(words::unchanged(session.mode(), again));
                }
                idle = if changed || (ran && !again) {
                    0
                } else {
                    idle + 1
                };
            }
        }
        if let Some(end) = halted(session) {
            return ended(end);
        }
        if idle >= task.run.no_progress_turns {
            return ended(End::NoProgress);
        }
        if steps == task.run.max_steps {
            return ended(End::Steps);
        }
        steps += 1;
        let instructions = words::instructions(session.desktop(), task.run, app.as_deref());
        let earlier = past.shown() + &noted.shown();
        let turn = Turn {
            instructions: &instructions,
            task: task.words,
            earlier: &earlier,
            answer: &answer,
            screen: screen.shown(),
        };
        let asking = session.now();
        let said = model.reply(&turn, &mut || {
            _ = session.may_act(platform);
            session.stopped()
        });
        let replied = session.now().saturating_sub(asking);
        let timing = Timing::replied(observe, replied, model.transport());
        // Stopped while the model was asked: what it answered is not read.
        if session.stopped() {
            return ended(End::Stopped);
        }
        let said = match said {
            Ok(said) => said,
            Err(error) => return ended(End::Model(error)),
        };
        // How a task ends inside this step, which used its look.
        let inside = |end| Ended {
            end,
            last_look: None,
        };
        match reply::parse(&said, task.limits.batch_lines) {
            Err(why) => {
                answer = words::asked_again(&why);
                let took = Took::Nothing(why);
                told(Step { said, took, timing });
                unusable += 1;
                if unusable > task.run.ask_again {
                    return inside(End::NoCommand);
                }
            }
            Ok(Reply::Fail(reason)) => {
                let took = Took::Fail(reason.clone());
                told(Step { said, took, timing });
                return inside(End::Failed(reason));
            }
            Ok(Reply::Done(reason)) => {
                unusable = 0;
                last = Some(Last::Claim {
                    said,
                    reason,
                    timing,
                });
            }
            Ok(Reply::Lines(lines, notes)) => {
                unusable = 0;
                noted.add(steps, &notes);
                let sent = session.now();
                let mut brought = |platform: &dyn Platform, windows| {
                    let given = window(platform, windows)?;
                    app = Some(given.app.clone());
                    Ok(given)
                };
                let result = session.run_opening(platform, number, &lines, &mut brought);
                let ran_for = session.now().saturating_sub(sent);
                let timing = timing.ran(ran_for, session.responded());
                answer = words::answered(&result, session.mode());
                let done = result.as_ref().map_or(0, |result| result.done);
                let sent = past::lines(&lines, done, session.mode(), &screen);
                let ran = done > 0;
                let asked = unanswered(&result);
                let again = match session.mode() {
                    Mode::DryRun => false,
                    Mode::Background | Mode::Auto | Mode::Drive => tried.contains(&lines),
                };
                if !again {
                    tried.push(lines.clone());
                }
                let took = Took::Lines {
                    lines,
                    answer: result,
                };
                told(Step { said, took, timing });
                if let Some(asked) = asked {
                    return inside(End::NeedsConfirm(asked));
                }
                last = Some(Last::Lines { ran, again, sent });
            }
        }
        shown = Some(screen);
    }
}

/// Why the run ends when the person has stopped or paused the session.
/// The stop outranks the pause, as in the session.
fn halted(session: &Session) -> Option<End> {
    if session.stopped() {
        Some(End::Stopped)
    } else if session.paused() {
        Some(End::Paused)
    } else {
        None
    }
}

/// What the session answered for a line that waited for the person's yes
/// and did not get it. None for a batch that met no such line.
pub(super) fn unanswered(result: &Result<BatchResult, Error>) -> Option<String> {
    let error = match result {
        Ok(result) => &result.stopped.as_ref()?.error,
        Err(error) => error,
    };
    match error.code {
        ErrorCode::NeedsConfirm => Some(error.message.clone()),
        ErrorCode::InvalidArgs
        | ErrorCode::InvalidCommand
        | ErrorCode::InvalidConfig
        | ErrorCode::Io
        | ErrorCode::NeedsDrive
        | ErrorCode::PermissionMissing
        | ErrorCode::Refused
        | ErrorCode::StaleRef
        | ErrorCode::Unsupported => None,
    }
}
