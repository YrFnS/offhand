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
//!   A clock or a progress bar never holds: once the model was told which
//!   few texts changed, `done` said again is taken though the same texts
//!   changed again, and nothing else did (see `changing`).
//!   A look that could not read the window agrees with nothing: when the
//!   window could not be read as the model said `done`, or on the look
//!   after, the model is told so and the task goes on. So while no window
//!   can be read, only `fail` or a limit ends the task.
//! - `fail`, at once.
//! - `run.max_steps` replies, whatever became of each.
//! - `run.max_millis`, the time of the whole task. It is looked at before
//!   each reply and each line, and a model that is awaited then is given up
//!   (see `Model::reply`). A line that runs then runs to its end, and a
//!   `done` that came in time is still held against a fresh look.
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
//!   (`needs_confirm`), theirs or because the run has put the
//!   `run.max_questions` questions it may. The model is not asked again, so it cannot put the
//!   same question to the person a second time. In a dry run nobody is
//!   asked, and the run ends where a real one would ask.
//! - The person's stop, and in drive and auto mode a pause by their own
//!   mouse or keyboard, which ends the run as it ends a batch. The loop
//!   lifts neither. A model that waits for its reply is lent a look at the stop
//!   key (see `Model::reply`), and a reply that comes after a stop is not
//!   read.
//! - A model that gives no reply. One whose service failed for a moment is
//!   asked again first (see `again`).
//!
//! Every other answer of a batch (`refused`, `needs_drive`, `stale_ref`
//! and the rest) is told to the model, and the task goes on.

use std::time::Duration;

use super::again;
use super::changing::Changing;
use super::look::look;
use super::model::{Model, Turn};
use super::noted::Noted;
use super::past::{self, Past};
use super::pictured::picture;
use super::reply::{self, Reply};
use super::step::{Check, End, Step, Took};
use super::timing::{Ended, Timing};
use super::words;
use crate::actions::Command;
use crate::config::{Limits, Run, ScreenshotSettings};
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
    /// How the pictures of a window with little to read are taken, for a
    /// model that takes them. None: no picture is (see `pictured`).
    pub pictures: Option<&'a ScreenshotSettings>,
}

/// The reply before the look that is being taken.
enum Last {
    /// `done`, for this reason; `said` is the whole reply, and `timing`
    /// what its step took up to the reply.
    Claim {
        said: String,
        reason: String,
        pictured: bool,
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
    let (mut past, mut noted) = (
        Past::new(task.run.remembers),
        Noted::new(task.run.remembers),
    );
    session.ends_in(Duration::from_millis(task.run.max_millis));
    let mut changing = Changing::default();
    let may_change = task.run.changing_texts;
    loop {
        let looked = session.now();
        let mut screen = look(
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
            None => changing.forget(),
            Some(Last::Claim {
                said,
                reason,
                pictured,
                timing,
            }) => {
                let check = changing.check(shown.as_ref(), &screen, may_change);
                let took = Took::Done {
                    reason: reason.clone(),
                    check,
                };
                told(Step {
                    said,
                    took,
                    pictured,
                    timing,
                });
                answer = match check {
                    Check::Same | Check::Ticking => return ended(End::Done(reason)),
                    Check::Changed => words::changed_since(&reason, changing.told(may_change)),
                    Check::Unread => words::unread_since(&reason),
                };
                idle = if changed { 0 } else { idle + 1 };
            }
            Some(Last::Lines { ran, again, sent }) => {
                changing.forget();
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
        if session.out_of_time() {
            return ended(End::Time);
        }
        if steps == task.run.max_steps {
            return ended(End::Steps);
        }
        steps += 1;
        let mut again = |session: &mut Session, platform: &mut dyn Platform| {
            let (number, app) = (&mut number, &mut app);
            look(session, platform, window, task.limits, number, app, true)
        };
        let (of, begun) = (task.pictures, session.now());
        let picture = picture(session, platform, model, of, &mut screen, &mut again);
        let pictured = picture.is_some();
        let observe = observe + session.now().saturating_sub(begun);
        let instructions = words::instructions(session.desktop(), task.run, app.as_deref());
        let earlier = past.shown() + &noted.shown();
        let turn = Turn {
            instructions: &instructions,
            task: task.words,
            earlier: &earlier,
            answer: &answer,
            screen: screen.shown(),
            picture: picture.as_ref(),
        };
        let asking = session.now();
        let said = again::reply(model, &turn, task.run, session, platform);
        let replied = session.now().saturating_sub(asking);
        let timing = Timing::replied(observe, replied, model.transport());
        // Stopped while the model was asked: what it answered is not read.
        if session.stopped() {
            return ended(End::Stopped);
        }
        let said = match said {
            Ok(said) => said,
            Err(_) if session.out_of_time() => return ended(End::Time),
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
                told(Step {
                    said,
                    took,
                    pictured,
                    timing,
                });
                unusable += 1;
                if unusable > task.run.ask_again {
                    return inside(End::NoCommand);
                }
            }
            Ok(Reply::Fail(reason)) => {
                let took = Took::Fail(reason.clone());
                told(Step {
                    said,
                    took,
                    pictured,
                    timing,
                });
                return inside(End::Failed(reason));
            }
            Ok(Reply::Done(reason)) => {
                unusable = 0;
                last = Some(Last::Claim {
                    said,
                    reason,
                    pictured,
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
                    Mode::Guide | Mode::Background | Mode::Auto | Mode::Drive => {
                        tried.contains(&lines)
                    }
                };
                if !again {
                    tried.push(lines.clone());
                }
                let took = Took::Lines {
                    lines,
                    answer: result,
                };
                told(Step {
                    said,
                    took,
                    pictured,
                    timing,
                });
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
