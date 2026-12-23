//! A choice in a combo box whose app puts the options in only as the list
//! opens (`CBN_DROPDOWN`): the list is opened for them and closed again,
//! and the option is looked for after that.
//!
//! What the app does as its list opens is its own affair. Three things it
//! did, on Windows Forms windows with version 5 and version 6 of the
//! controls, and what is done about each:
//! - It put its options in again, the same or others, and what was chosen
//!   went with the old ones, with no word to the app. When nothing else is
//!   chosen, the old choice is put back. An app that chose another option
//!   then, as Windows Forms does when its data is set again, keeps that.
//! - It took longer than the wait. A message that is waited for no more is
//!   handled all the same, so the list opened later and stayed open. The
//!   message that closes it is left for the app to find.
//! - It showed a modal box. That ends the wait for a call (`until_modal`),
//!   and says that a press was done; here it comes before the choice. So a
//!   choice is made or given up by whoever is first (`Turn`): the thread
//!   that makes it, or the caller whose wait has ended.

use std::sync::{Arc, OnceLock};
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{E_ABORT, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CB_GETCURSEL, CB_SETCURSEL, CB_SHOWDROPDOWN, GA_ROOT, GetAncestor, PostMessageW,
    WM_GETTEXTLENGTH,
};
use windows::core::{HRESULT, HSTRING, Result};

use super::Control;
use crate::classic::CHOICE_LOST;
use crate::until_modal;

/// How long the caller may take to give a choice up once a box is there.
const GIVES_UP: Duration = Duration::from_secs(1);
/// The wait between two looks for that box.
const LOOK: Duration = Duration::from_millis(50);

/// Whether a choice was begun, or given up: the first to say so decides.
#[derive(Debug, Clone, Default)]
pub(crate) struct Turn(Arc<OnceLock<bool>>);

impl Turn {
    /// Called before anything is chosen. Fails when that was given up.
    pub(crate) fn begin(&self) -> Result<()> {
        if *self.0.get_or_init(|| true) {
            return Ok(());
        }
        // Nobody hears this: the caller waits no more.
        Err(E_ABORT.into())
    }

    /// Gives the choice up. True when nothing was chosen, and then nothing
    /// will be.
    pub(crate) fn give_up(&self) -> bool {
        !*self.0.get_or_init(|| false)
    }

    fn begun(&self) -> bool {
        self.0.get() == Some(&true)
    }

    fn given_up(&self) -> bool {
        self.0.get() == Some(&false)
    }
}

impl Control {
    /// `choose_named` in the options the app puts in as the list opens. The
    /// list is closed again before that: one of version 6 is left with an
    /// option that was only looked at while it was open. When nothing is
    /// chosen, not by the app either, what was chosen before is again.
    // shortcut: options that come later than the app's answer to the opening,
    // or go as the list closes, are not found; wait and look in the open list
    // when an app that does so is met.
    pub(in crate::classic) fn choose_opened(self, name: &HSTRING, turn: &Turn) -> Result<bool> {
        let place = self.send(CB_GETCURSEL, 0, 0)?;
        let length = usize::try_from(self.send(WM_GETTEXTLENGTH, 0, 0)?).unwrap_or(0);
        let old = HSTRING::from_wide(&self.units(length + 1)?);
        self.open_and_close(turn)?;
        let chosen = self.choose_named(name, turn);
        if turn.begun() || self.put_back(place, &old)? {
            return chosen;
        }
        Err(HRESULT(CHOICE_LOST as i32).into())
    }

    /// Opens the list and closes it. One that the app opens too late for
    /// that is closed once it is open.
    // shortcut: a list that opens after a box is closed stays open when this
    // process has ended by then, or when a second box follows at once; hand
    // the closing to a process that stays when that is met.
    fn open_and_close(self, turn: &Turn) -> Result<()> {
        let close = || self.send(CB_SHOWDROPDOWN, 0, 0).map(|_| ());
        let Err(late) = self.send(CB_SHOWDROPDOWN, 1, 0).and_then(|_| close()) else {
            return Ok(());
        };
        // The loop of a box would take the message at once, when the list is
        // yet to open. The caller has given up by then and waits no more.
        // SAFETY: a handle that names no window makes the call return null.
        let window = unsafe { GetAncestor(self.window(), GA_ROOT) };
        let until = Instant::now() + GIVES_UP;
        while until_modal::in_front_of(window).is_some()
            && (turn.given_up() || Instant::now() < until)
        {
            sleep(LOOK);
        }
        let (to, nothing) = (Some(self.window()), (WPARAM(0), LPARAM(0)));
        // SAFETY: the call takes its arguments by value; a handle that names
        // no window makes it fail.
        _ = unsafe { PostMessageW(to, CB_SHOWDROPDOWN, nothing.0, nothing.1) };
        if turn.given_up() {
            // Its answer comes when the app is through with its list.
            return close();
        }
        Err(late)
    }

    /// Turns a fixed combo box that has lost its choice back to what it
    /// showed, `old` at `place`, with no word to its app, which was told of
    /// no other choice. When the app has another option there now, that is
    /// the first called `old`. False when the box does not show `old` then.
    fn put_back(self, place: isize, old: &HSTRING) -> Result<bool> {
        // Windows keeps a choice on its option when others come or go before
        // it. So this is the old one, or one the app made and knows of.
        if self.send(CB_GETCURSEL, 0, 0)? >= 0 {
            return self.reads(old);
        }
        if place < 0 {
            return Ok(true);
        }
        self.send(CB_SETCURSEL, place as usize, 0)?;
        if self.reads(old)? || self.seek(old)?.is_some() {
            return Ok(true);
        }
        self.send(CB_SETCURSEL, usize::MAX, 0)?;
        Ok(false)
    }
}
