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
//! - The line of a task that is one plain command, once it ran (see `plain`).
//!   Nobody said what the window has to show then, so no look follows.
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
//! A line the person types meanwhile is a new task (`Task::typed`). It takes
//! the place of the old one from the next step on: the reply that is awaited
//! or run by then is still of the old one. A `done` or a `fail` of the old one
//! then ends nothing. The limits on steps and on time go on counting, and the
//! model is shown its earlier lines and notes as before.
//!
//! Every other answer of a batch (`refused`, `needs_drive`, `stale_ref`
//! and the rest) is told to the model, and the task goes on.

use std::time::Duration;

use super::again;
use super::arriving::{Arriving, noting};
use super::changing::Changing;
use super::ends::{halted, unanswered};
pub(super) use super::given::Task;
use super::look::look;
use super::model::{Model, ModelError, Turn};
use super::noted::Noted;
use super::past::{self, Past};
use super::pictured::picture;
use super::plain::Plain;
use super::reply::{self, Reply};
use super::step::{Check, End, Step, Took};
use super::timing::{Ended, Timing};
use super::words;
use crate::actions::Command;
use crate::modes::Mode;
use crate::platform::Platform;
use crate::session::{ChooseWindow, Session};

/// The reply before the look that is being taken.
enum Last {
    /// `done`, for this reason, in the step so far: what became of it is
    /// known after this look.
    Claim { reason: String, step: Box<Step> },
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
    let mut words = task.words.to_owned();
    let mut plain = Plain::of(&words).filter(|_| task.plain);
    // A task the person typed while a reply ended the one before.
    let mut next: Option<String> = None;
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
        let mut done = None;
        match last.take() {
            None => changing.forget(),
            Some(Last::Claim { reason, mut step }) => {
                let check = changing.check(shown.as_ref(), &screen, may_change);
                step.took = Took::Done {
                    reason: reason.clone(),
                    check,
                };
                told(*step);
                answer = match check {
                    Check::Same | Check::Ticking => {
                        let answer = words::was_done(&reason);
                        done = Some(End::Done(reason));
                        answer
                    }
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
        let typed = (task.typed)().or(next.take());
        if let Some(end) = done.filter(|_| typed.is_none()).or_else(|| halted(session)) {
            return ended(end);
        }
        if let Some(typed) = typed {
            answer = words::new_task(&answer);
            (idle, unusable) = (0, 0);
            tried.clear();
            plain = Plain::of(&typed).filter(|_| task.plain);
            words = typed;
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
        let plain = plain
            .take()
            .and_then(|plain| plain.line(session.was_shown()));
        let of = task.pictures.filter(|_| plain.is_none());
        let begun = session.now();
        let picture = picture(session, platform, model, of, &mut screen, &mut again);
        let pictured = picture.is_some();
        let observe = observe + session.now().saturating_sub(begun);
        let instructions = words::instructions(session.desktop(), task.run, app.as_deref());
        let earlier = past.shown() + &noted.shown();
        let turn = Turn {
            instructions: &instructions,
            task: &words,
            earlier: &earlier,
            answer: &answer,
            screen: screen.shown(),
            picture: picture.as_ref(),
        };
        let asking = session.now();
        let most = task.limits.batch_lines;
        let mut arriving = Arriving::new(number, most, window, &mut app);
        let said = match plain.clone() {
            Some(line) => Ok(line),
            None => {
                let pieces = task.run.lines_as_they_arrive && session.takes_pieces();
                let arriving = pieces.then_some(&mut arriving);
                again::reply(model, &turn, task.run, session, platform, arriving)
            }
        };
        let plain = plain.is_some();
        let replied = session.now().saturating_sub(asking);
        // The lines that ran while the reply was written, and what they took.
        let (said, mut ran) = match arriving.ends(said, session, platform) {
            Ok(ran) => (Ok(ran.said.clone()), Some(ran)),
            Err(said) => (said, None),
        };
        let took = ran.as_ref().map_or(Duration::ZERO, |ran| ran.took);
        let replied = replied.saturating_sub(took);
        let timing = Timing::replied(observe, replied, model.transport(), model.tokens());
        // Stopped while the model was asked: what it answered is not read.
        if session.stopped() && ran.is_none() {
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
        let step = |said, took, timing| Step {
            said,
            plain,
            took,
            pictured,
            timing,
        };
        let parsed = match &mut ran {
            Some(ran) => Ok(Reply::Lines(
                std::mem::take(&mut ran.lines),
                std::mem::take(&mut ran.notes),
            )),
            None => reply::parse(&said, most),
        };
        match parsed {
            Err(why) => {
                answer = words::asked_again(&why);
                let took = Took::Nothing(why);
                told(step(said, took, timing));
                unusable += 1;
                if unusable > task.run.ask_again {
                    next = (task.typed)();
                    if next.is_none() {
                        return inside(End::NoCommand);
                    }
                }
            }
            Ok(Reply::Fail(reason)) => {
                let took = Took::Fail(reason.clone());
                told(step(said, took, timing));
                next = (task.typed)();
                if next.is_none() {
                    return inside(End::Failed(reason));
                }
                answer = words::was_failed(&reason);
            }
            Ok(Reply::Done(reason)) => {
                unusable = 0;
                // Held against the next look, which says what became of it.
                let check = Check::Unread;
                let took = Took::Done {
                    reason: reason.clone(),
                    check,
                };
                let step = Box::new(step(said, took, timing));
                last = Some(Last::Claim { reason, step });
            }
            Ok(Reply::Lines(lines, notes)) => {
                unusable = 0;
                noted.add(steps, &notes);
                let (result, ran_for, broke) = if let Some(ran) = ran {
                    (Ok(ran.result), ran.took, ran.broke)
                } else {
                    let sent = session.now();
                    let brought = &mut noting(window, &mut app);
                    let result = session.run_opening(platform, number, &lines, brought);
                    (result, session.now().saturating_sub(sent), None)
                };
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
                let over = result.as_ref().is_ok_and(|ran| ran.stopped.is_none());
                let reason = words::ran_plain(&said, session.mode());
                let took = Took::Lines {
                    lines,
                    answer: result,
                };
                told(step(said, took, timing));
                if let Some(asked) = asked {
                    return inside(End::NeedsConfirm(asked));
                }
                if let Some(broke @ ModelError::Final(_)) = broke
                    && !session.out_of_time()
                    && halted(session).is_none()
                {
                    return inside(End::Model(broke));
                }
                if plain && over && halted(session).is_none() {
                    next = (task.typed)();
                    if next.is_none() {
                        return inside(End::Done(reason));
                    }
                }
                last = Some(Last::Lines { ran, again, sent });
            }
        }
        shown = Some(screen);
    }
}
