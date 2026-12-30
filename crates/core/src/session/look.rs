//! A line that reads the window while it runs, again and again until it
//! sees what it is after: `wait "text"`, and `names` for a line that calls
//! its element by name.
//!
//! Such a reading ends the life of the handles the caller's numbers stand
//! on (`Platform::snapshot`), so the session keeps it beside the snapshot
//! the caller was shown, as `later`, and acts through its handles. A number
//! is good after it as long as it is known to be the same element's (see
//! `same_element`), and stale otherwise.

use std::ops::Range;
use std::time::Duration;

use super::batch::Session;
use super::last_seen::LastSeen;
use super::names::named_elements;
use super::own_desktop::no_window;
use crate::actions::Command;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Element, Snapshot, Unsearched};
use crate::platform::Platform;
use crate::text::{fold, quote};

/// The least rest between two looks. After a look that took longer it rests
/// as long as that took, so a slow app has half its time to itself.
const REST: Duration = Duration::from_millis(100);

/// How many times as long as a whole read of a long window took it is only
/// looked at, before it is read again for what is off screen.
const PER_READ: u32 = 5;

/// The most characters of the awaited text an error repeats.
const SAID_CHARS: usize = 40;

impl Session {
    /// The reading whose handles are good: the last a line made, or the one
    /// the caller was shown.
    pub(super) fn live(&self) -> Option<&Snapshot> {
        self.later.as_ref().or(self.snapshot.as_ref())
    }

    /// Whether `#id` of the snapshot the caller was shown is the same
    /// element in the live reading.
    pub(super) fn holds(&self, id: u32) -> bool {
        self.later.is_none() || same_element(self.snapshot.as_ref(), self.later.as_ref(), id)
    }

    /// Whether the live reading is known to show the window as it is on
    /// screen now, so that a name need not be read for, where no line acted
    /// since the window was read at rest: no look since that read said that
    /// it moved, and one look now says so too. False where no look can tell
    /// (`moved`).
    pub(super) fn reads_still(&mut self, platform: &mut dyn Platform) -> bool {
        !self.strayed && self.moved(platform) == Some(false)
    }

    /// Whether such a look sees every element `line` acts on: each is one
    /// the live reading prints, as on screen, and no password field. Of any
    /// other the look says nothing, and only a read tells what has its name.
    pub(super) fn looked_at(&self, line: &Command) -> bool {
        let most = self.limits.snapshot_elements;
        let printed = self.live().map(|live| live.printed(most));
        let seen = |id: u32| {
            let printed = printed.iter().flatten();
            let mut seen = printed.filter(|element| element.id == id);
            seen.any(|element| !element.state.password)
        };
        named_elements(line).into_iter().all(seen)
    }

    /// Reads the window into `later`. The element typed text goes to is one
    /// of the reading before, so it is forgotten when its number may not be
    /// that element's any more.
    pub(super) fn read_later(&mut self, platform: &mut dyn Platform) -> Result<(), Error> {
        let window = self.window.ok_or_else(no_window)?;
        let typing = self.typing.take();
        // A read that fails ends the old handles too: a line that has one
        // is `stale_ref` from then on.
        let before = self.later.take();
        let now = Snapshot::read(platform, window)?;
        let before = before.as_ref().or(self.snapshot.as_ref());
        self.typing = typing.filter(|id| same_element(before, Some(&now), *id));
        (self.later, self.strayed) = (Some(now), false);
        Ok(())
    }

    /// Reads the window until `seen` finds in it what the line is after,
    /// and for `most` milliseconds: what it found, or None. The person's
    /// stop ends the rest between two looks at once, as it ends a `wait`.
    ///
    /// A long window is read whole again only once what is on screen of it
    /// moved (see `Platform::moved`), now and then for the rest of it (see
    /// `PER_READ`), and a last time as time runs out. A read that fails is
    /// tried again too, as `settle` does: a window can be unreadable while
    /// one page takes another's place.
    ///
    /// Nothing cuts a read short, so the last one begins early, by the time
    /// the one before took, and ends about when time is up. Only where one
    /// read takes more than half of `most` does the last one begin when time
    /// is up, and then it ends later by the time it takes.
    pub(super) fn look_until<T>(
        &mut self,
        platform: &mut dyn Platform,
        most: u32,
        mut seen: impl FnMut(&Snapshot) -> Option<T>,
    ) -> Result<Option<T>, Error> {
        let until = self.now() + Duration::from_millis(most.into());
        let until = self.opening.until.take().unwrap_or(until);
        let mut last = false;
        loop {
            let started = self.now();
            let read = self.read_later(platform);
            if let Err(gone) = &read
                && gone.code == ErrorCode::StaleRef
            {
                // Another window of its app may take its place (`brought`).
                self.opening.gone = Some(until);
                return Err(gone.clone());
            }
            let found = self.later.as_ref().and_then(&mut seen);
            if found.is_some() {
                return Ok(found);
            }
            let mut looked = self.now();
            if last || looked >= until {
                return read.map(|()| None);
            }
            let took = looked.saturating_sub(started);
            let early = until.saturating_sub(took);
            let ending = if looked <= early { early } else { until };
            let mut rest = REST.max(took);
            let again = looked + rest * PER_READ;
            loop {
                // With no time for a read and one more, the next is the last.
                last = looked + rest + took > early;
                let next = if last { ending } else { looked + rest };
                self.rest_watched(platform, next.saturating_sub(looked))?;
                let started = self.now();
                if last || read.is_err() || started >= again || self.moved(platform) != Some(false)
                {
                    break;
                }
                looked = self.now();
                rest = REST.max(looked.saturating_sub(started));
            }
        }
    }

    /// Sleeps `time` as a `wait` line does: the person's stop ends it, and
    /// while a drive batch runs their own input. A paused session runs none,
    /// and may still be read. In auto mode a look goes on: what a watch that
    /// runs saw meanwhile stops the next line that takes real input.
    pub(super) fn rest_watched(
        &mut self,
        platform: &mut dyn Platform,
        time: Duration,
    ) -> Result<(), Error> {
        match self.mode {
            Mode::Drive if !self.paused() => {
                let (stop_key, sleep) = (&mut self.stop_key, &mut *self.pause);
                self.person.wait(platform, stop_key, time, sleep)
            }
            Mode::DryRun | Mode::Guide | Mode::Background | Mode::Auto | Mode::Drive => {
                self.rest(platform, time)
            }
        }
    }

    /// `wait "text"`. The value of a password field is in no reading, so no
    /// text is looked for there. A text is not gone while there are rows whose
    /// columns were not read, a web page is not there to read or the window
    /// has more in it than one read takes, nor when it
    /// was last seen in a list or a text that is read in part and may still be
    /// in the rest (see `last_seen`). A dry run waits for nothing, as with a
    /// time.
    pub(super) fn wait_for(
        &mut self,
        platform: &mut dyn Platform,
        text: &str,
        gone: bool,
        millis: Option<u32>,
    ) -> Result<(), Error> {
        let most = millis.unwrap_or(self.limits.wait_millis);
        match self.mode {
            Mode::DryRun => return Ok(()),
            Mode::Guide | Mode::Background | Mode::Auto | Mode::Drive => {}
        }
        let wanted = fold(text);
        let holds = |held: &str| fold(held).contains(&wanted);
        let shown =
            |element: &Element| holds(&element.name) || element.value.as_deref().is_some_and(holds);
        let mut there = false;
        let mut in_rest = false;
        let mut in_page = false;
        let mut in_cut = false;
        let known = [&self.later, &self.snapshot].into_iter().flatten();
        let mut last = known.flat_map(|known| LastSeen::of(known, shown)).next();
        let ended = self.look_until(platform, most, |now| {
            let seen = LastSeen::of(now, shown);
            there = seen.is_some();
            last = seen.or(last.take());
            in_rest = !there && last.as_ref().is_some_and(|last| last.may_be_unread(now));
            let unread = |element: &Element| element.state.columns_unread;
            let no_page =
                |element: &Element| element.state.page_unread || element.state.page_withheld;
            in_page = !there && now.elements().iter().any(no_page);
            let cut = |element: &Element| element.state.elements_unread;
            in_cut = !there && now.elements().iter().any(cut);
            let not_all = in_rest || in_page || in_cut || now.elements().iter().any(unread);
            let may_be = there || gone && not_all;
            (may_be != gone).then_some(())
        })?;
        ended.ok_or_else(|| {
            let what = match (gone, there) {
                (false, _) => "was not seen",
                (true, true) => "was still there",
                (true, false) if in_page => {
                    "can still be in the web page, which was not there to read,"
                }
                (true, false) if in_rest => "was last seen where not all is read,",
                (true, false) if in_cut => {
                    "can still be in the part of the window that is too much for one read,"
                }
                (true, false) => "can still be in rows whose columns were not read,",
            };
            let text = quote(text, SAID_CHARS);
            let mut message = format!("the text {text} {what} after {most} ms");
            if (!gone || in_rest)
                && let Some(now) = &self.later
            {
                for note in Unsearched::of(now.elements()).notes() {
                    message += &format!("; {note}");
                }
            }
            Error::new(ErrorCode::StaleRef, message)
        })
    }
}

/// Whether `#id` is one and the same element in both readings, for certain:
///
/// 1. Every element has the role and the name it had, which is what a mark
///    compares (`Snapshot::mark`).
/// 2. The OS says nothing else (see `RawElement::identity`).
/// 3. It is the only one of its role and name. When another is there, the
///    two can have changed places, as rows do that are sorted. Then the OS
///    must say that it is the same, and since an app may number its rows by
///    their places, its row must hold what it held too.
fn same_element(one: Option<&Snapshot>, other: Option<&Snapshot>, id: u32) -> bool {
    let (Some(one), Some(other)) = (one, other) else {
        return false;
    };
    let identities = (one.identity(id), other.identity(id));
    let (one, other) = (one.elements(), other.elements());
    let named = |element: &Element| (element.role, element.name.clone());
    let alike = one.len() == other.len() && one.iter().map(named).eq(other.iter().map(named));
    let Some(at) = one.iter().position(|element| element.id == id) else {
        return false;
    };
    let told_apart = matches!(identities, (Some(was), Some(is)) if was != is);
    if !alike || told_apart {
        return false;
    }
    let twin = |place: usize| {
        let found = &one[place];
        place != at && found.role == one[at].role && found.name == one[at].name
    };
    if !(0..one.len()).any(twin) {
        return true;
    }
    let held = |element: &Element| {
        let state = element.state;
        let chosen = (state.checked, state.selected, state.expanded);
        (element.value.clone(), chosen)
    };
    let row = row(one, at, twin);
    matches!(identities, (Some(_), Some(_)))
        && one[row.clone()]
            .iter()
            .map(held)
            .eq(other[row].iter().map(held))
}

/// The row of the element at `at`: the most there is around it with no
/// `twin` of it inside.
fn row(all: &[Element], at: usize, twin: impl Fn(usize) -> bool) -> Range<usize> {
    let below = |top: usize| {
        let inside = all[top + 1..].iter();
        let inside = inside.take_while(|element| element.depth > all[top].depth);
        top..top + 1 + inside.count()
    };
    let (mut row, mut top) = (at..at + 1, Some(at));
    while let Some(next) = top {
        let around = below(next);
        if around.clone().any(&twin) {
            break;
        }
        row = around;
        top = (0..next).rfind(|&place| all[place].depth < all[next].depth);
    }
    row
}
