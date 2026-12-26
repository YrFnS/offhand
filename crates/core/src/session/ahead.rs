//! A yes to the Send of one window that the person gives before they leave.
//!
//! `lasting` asks while a task runs, and its yes ends with the session. A
//! person who goes away, with an agent that starts offhand again and again,
//! gives theirs first: `offhand allow` asks them in the same dialog of the OS,
//! and holds the yes in its own memory for as long as it runs. No file has it,
//! since the agent it is about could write one. A session asks the platform,
//! which takes the word of a process of this same program and of no other.
//!
//! It covers the buttons a yes of `lasting` may be to, whichever of those names
//! they have, in one window and on one site, for every session of the computer. It ends with its time, when the person stops
//! the agents or that command, and when the window closes.

use std::thread;
use std::time::{Duration, Instant, SystemTime};

use super::ask::Asking;
use super::lasting::{self, Button, for_minutes, in_a_document, site};
use super::stop_key::StopKey;
use crate::agents::Seat;
use crate::config::Safety;
use crate::error::{Error, ErrorCode};
use crate::perception::{Role, Snapshot};
use crate::platform::{Ahead, Answer, Holds, MadeBy, Platform, Window};
use crate::safety::RiskRules;
use crate::text::{quote_shown, shorten, visible};

/// How long the holder sleeps between two looks at its window.
const LOOK: Duration = Duration::from_secs(1);

/// How long a yes holds after such a look: a few of them, for a busy computer.
const LEASE: Duration = Duration::from_secs(3);

/// How the time of a yes ended, when nobody stopped it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Over {
    Time,
    Closed,
}

impl Asking {
    /// Whether the person said yes to `button` ahead, and it still holds.
    pub fn ahead(&self, platform: &mut dyn Platform, button: &Button) -> bool {
        if self.lasting.is_zero() {
            return false;
        }
        let Some(ahead) = platform.ahead(button.window) else {
            return false;
        };
        let by = platform.made_by(button.window);
        matches!(by, MadeBy::Process { .. })
            && ahead.window == button.window
            && ahead.by == by
            && ahead.site == button.site
    }
}

/// What a yes to `window`, as `snapshot` read it, would cover.
fn covers(
    platform: &mut dyn Platform,
    window: &Window,
    snapshot: &Snapshot,
    rules: &RiskRules,
) -> Result<Ahead, Error> {
    let by = platform.made_by(window.handle);
    if !matches!(by, MadeBy::Process { .. }) {
        return Err(Error::new(
            ErrorCode::Unsupported,
            "offhand cannot tell this window from a later one here, so no yes to it can last",
        ));
    }
    // The page of the button itself where it shows: an app that hides it
    // until there is something to send has it in its page as a rule.
    let all = snapshot.elements();
    let own = |id: u32| snapshot.owned(id).is_none();
    let sends = all
        .iter()
        .find(|one| one.role == Role::Button && own(one.id) && lasting::sends(&one.name, rules));
    let in_page = || {
        all.iter()
            .find(|one| own(one.id) && in_a_document(snapshot, one.id))
    };
    let document = || all.iter().any(|one| one.role == Role::Document);
    let site = match sends.or_else(in_page) {
        Some(one) => {
            let handle = snapshot.handle(one.id);
            let address = handle.map(|handle| platform.page(window.handle, handle));
            let address = address.transpose()?.flatten();
            let paged = in_a_document(snapshot, one.id);
            let site = address.as_deref().and_then(site);
            if site.is_none() && (paged || address.is_some()) {
                return Err(unread());
            }
            site
        }
        None if document() => return Err(unread()),
        None => None,
    };
    Ok(Ahead {
        window: window.handle,
        by,
        site,
    })
}

fn unread() -> Error {
    Error::new(
        ErrorCode::Unsupported,
        "the address of the page in this window cannot be read, so its Send is asked about each \
         time",
    )
}

/// Asks the person whether Send may be pressed in `window` for `minutes` with
/// no more questions, and gives what they said yes to.
pub fn ask_ahead(
    platform: &mut dyn Platform,
    window: &Window,
    minutes: u32,
    (safety, rules): (&Safety, &RiskRules),
) -> Result<Ahead, Error> {
    if safety.send_minutes == 0 {
        return Err(Error::new(
            ErrorCode::Refused,
            "safety.send_minutes is 0 in the config file: no yes lasts, and each Send is asked \
             about",
        ));
    }
    if platform.ahead(window.handle).is_some() {
        return Err(Error::new(
            ErrorCode::Refused,
            "another `offhand allow` holds a yes to this window; end that one first",
        ));
    }
    let snapshot = Snapshot::read(platform, window.handle)?;
    let ahead = covers(platform, window, &snapshot, rules)?;
    let asking = Asking::from_settings(safety);
    match asking.put(platform, &question(window, &ahead, minutes, &asking))? {
        Answer::Yes => Ok(ahead),
        Answer::No => Err(Error::new(
            ErrorCode::NeedsConfirm,
            "the person at the machine said no, so each Send is asked about",
        )),
        Answer::TimedOut => Err(Error::new(
            ErrorCode::NeedsConfirm,
            "nobody at the machine answered in time, so each Send is asked about",
        )),
    }
}

/// offhand's own words come first, as in every question.
fn question(window: &Window, ahead: &Ahead, minutes: u32, asking: &Asking) -> String {
    let seconds = asking.wait.as_millis().div_ceil(1000);
    let mut words = format!(
        "May AI agents press Send in the window below for the next {} without asking you?\n\
         No answer within {seconds} s means no.\n\n\
         offhand cannot see what is sent, or to whom. Say no to a window that can send money. It \
         counts for every agent that uses offhand on this computer, also one that starts later. \
         Paying and deleting still ask each time. The stop key ends it.\n\n\
         App: {}\nWindow: {}",
        for_minutes(minutes.into()),
        quote_shown(&window.app, asking.chars),
        quote_shown(&window.title, asking.chars),
    );
    if let Some(site) = &ahead.site {
        words.push_str(&format!(
            "\nPage: {}",
            shorten(&visible(site), asking.chars)
        ));
    }
    words
}

/// Waits until the yes `ahead` is over: `time` has passed, or its window is
/// gone. `refused` when the person stopped it, with the stop key or `offhand
/// stop`, and when it cannot be stopped so. `holds` is true from the first look
/// that found none of these until this returns.
pub fn hold_ahead(
    platform: &mut dyn Platform,
    seat: Option<Seat>,
    (ahead, holds, time): (&Ahead, &Holds, Duration),
    safety: &Safety,
) -> Result<Over, Error> {
    let mut stop_key = StopKey::from_settings(safety);
    stop_key.seat = seat;
    let over = watched(platform, &mut stop_key, (ahead, holds, time));
    holds.end();
    over
}

fn watched(
    platform: &mut dyn Platform,
    stop_key: &mut StopKey,
    (ahead, holds, time): (&Ahead, &Holds, Duration),
) -> Result<Over, Error> {
    let (began, clock) = (Instant::now(), SystemTime::now());
    loop {
        // The clock too: the other stands still while some computers sleep. One
        // that was set back says nothing.
        let passed = clock.elapsed().unwrap_or_default().max(began.elapsed());
        let Some(left) = time.checked_sub(passed).filter(|left| !left.is_zero()) else {
            return Ok(Over::Time);
        };
        stop_key.check(platform)?;
        if platform.made_by(ahead.window) != ahead.by {
            return Ok(Over::Closed);
        }
        holds.renew(left.min(LEASE));
        stop_key.wait(platform, left.min(LOOK), &mut thread::sleep)?;
    }
}
