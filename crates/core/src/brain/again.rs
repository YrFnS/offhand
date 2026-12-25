//! Asking the model for one reply, and asking it again when its service
//! failed for a moment.
//!
//! A reply is handed to the loop whole or not at all, so nothing of one
//! that failed was run, and asking again runs nothing twice. One whose lines
//! ran as they came (see `arriving`) is not asked again. Only a
//! `ModelError::Transient` is asked again, `run.retries` times at the most,
//! after a pause that doubles each time, the first `run.retry_millis`. The
//! person's stop and the end of the run's time end that pause as they end
//! the wait for a reply. Each try is of the same turn: the window is not
//! read anew, and the lines of a reply are checked against the screen as it
//! is when they run, as always.

use std::time::Duration;

use super::arriving::Arriving;
use super::model::{Model, ModelError, STOP_LOOK, Turn};
use crate::config::Run;
use crate::platform::Platform;
use crate::session::Session;

/// The model's reply to `turn`, or why there is none after the last try. With
/// `arriving` its lines are run as they come.
/// It returns early once the session is stopped or out of time, which the
/// caller looks at first.
pub(super) fn reply(
    model: &mut dyn Model,
    turn: &Turn<'_>,
    run: &Run,
    session: &mut Session,
    platform: &mut dyn Platform,
    mut arriving: Option<&mut Arriving<'_, '_>>,
) -> Result<String, ModelError> {
    let mut pause = Duration::from_millis(run.retry_millis);
    let mut tries = 0;
    loop {
        tries += 1;
        let said = match arriving.as_deref_mut() {
            None => model.reply(turn, &mut || {
                _ = session.may_act(platform);
                over(session)
            }),
            Some(arriving) => model.reply_in_parts(turn, &mut |part| {
                if let Some(part) = part {
                    arriving.take(part, session, platform);
                }
                _ = session.may_act(platform);
                over(session) || arriving.over()
            }),
        };
        let why = match said {
            Err(ModelError::Transient(why)) => why,
            Ok(_) | Err(ModelError::Final(_)) => return said,
        };
        if let Some(arriving) = arriving.as_deref_mut() {
            // What ran of it cannot be asked for as if it had not.
            if arriving.began() {
                return Err(ModelError::Transient(why));
            }
            arriving.again();
        }
        if over(session) || run.retries == 0 {
            return Err(ModelError::Transient(why));
        }
        if tries > run.retries {
            return Err(ModelError::Transient(format!(
                "{why}. It was asked {tries} times (run.retries)"
            )));
        }
        let mut left = pause;
        while !left.is_zero() && !over(session) {
            let slice = left.min(STOP_LOOK);
            // A key that cannot be watched stops the next line, not this.
            _ = session.rest(platform, slice);
            left -= slice;
        }
        if over(session) {
            return Err(ModelError::Transient(why));
        }
        pause = pause.saturating_mul(2);
    }
}

/// Whether nothing more of the run is wanted.
fn over(session: &mut Session) -> bool {
    session.stopped() || session.out_of_time()
}
