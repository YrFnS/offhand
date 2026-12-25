//! One window belongs to one agent.
//!
//! An agent claims the window a batch is about to act on, and holds the
//! claim for as long as its session has that window, also while it works
//! another of its own. The claim is a lock on one file for each window
//! handle, so two that ask at once get one yes, and the claim of a process
//! that died is free. The windows a claimed window owns, its menus and
//! dialogs, go with it, also while it is hidden itself.
//!
//! These files are made, removed and looked through only by who holds the
//! `door`, a lock taken for the moment it needs: a file that is removed
//! while another process has it open would else be two files, each locked
//! by an agent that takes itself for the only one.
//!
//! A session the person stopped runs no line again, and its process may
//! live on for hours, waiting for its client. So its windows are free. The
//! session lets go of them when it sees the stop (`Seat::rests`). One that
//! waits for its client does not see a stop from outside, and there the
//! next agent takes the window: when the stop was asked for, and the list
//! then does not say that a batch runs. A session says so before it looks
//! for a stop, and it looks before each line, so one that said nothing by
//! then finds the stop before its first line.
//!
//! A system gives the handle of a closed window to a new one, and who holds
//! the claim may not look for hours. So a claim says which process made its
//! window, and the next agent that claims any window takes away each claim
//! whose window is gone, or of another process by now.

use super::entry::{Entry, Named};
use super::files::{a_moment, failed};
pub(super) use super::lock::{Claim, door};
use super::lock::{Numbered, Owner, erase, holder, others, owner, paths, take};
use super::seat::{Doing, Held, Part, Seat};
use crate::error::{Error, ErrorCode};
use crate::platform::{MadeBy, WindowHandle};
use crate::text::{printable, quote};

/// What a platform says goes with a window: those it owns
/// (`Platform::owned`), and those that own it (`Platform::owners`).
type Kin<'a> = &'a mut dyn FnMut(WindowHandle) -> Result<Vec<WindowHandle>, Error>;

/// What a platform says of who made a window (`Platform::made_by`).
pub(super) type Makes<'a> = &'a mut dyn FnMut(WindowHandle) -> MadeBy;

/// The one of `others` that owns `window` or that `window` owns. A window
/// that is gone, or on another desktop, owns nothing on this one.
fn goes_with(
    window: WindowHandle,
    others: Vec<WindowHandle>,
    kin: Kin<'_>,
) -> Result<Option<WindowHandle>, Error> {
    let mut kin = |of| match kin(of) {
        Err(gone) if gone.code == ErrorCode::StaleRef => Ok(Vec::new()),
        answer => answer,
    };
    if others.is_empty() {
        return Ok(None);
    }
    let mine = kin(window)?;
    for other in others {
        if mine.contains(&other) || kin(other)?.contains(&window) {
            return Ok(Some(other));
        }
    }
    Ok(None)
}

/// `agent 2 (claude-code)` and `agent 2`, for a message, where the list says
/// who it is.
fn agent_named(agent: Option<&Entry>) -> (String, String) {
    agent.map_or_else(
        || ("another agent".to_owned(), "that agent".to_owned()),
        |agent| {
            let whom = format!("agent {}", agent.number);
            (format!("{whom} ({})", printable(&agent.client)), whom)
        },
    )
}

impl Doing {
    /// Its windows as the list has them, the current one first.
    pub(super) fn told(&self) -> impl Iterator<Item = Named> {
        let claimed = |window| (self.claims.iter()).any(|claim| claim.window.window == window);
        let windows = self.windows.iter();
        windows.map(move |(window, named)| Named {
            claimed: claimed(*window),
            ..named.clone()
        })
    }
}

impl Seat {
    /// Whether this session works `window`.
    pub fn holds(&self, window: WindowHandle) -> bool {
        self.claimed(window).is_some()
    }

    /// What the file of its claim on `window` says. None without one.
    fn claimed(&self, window: WindowHandle) -> Option<Owner> {
        let mut told = self.0.held.told();
        let claims = &told.part(self.0.index)?.claims;
        let claim = claims.iter().find(|claim| claim.window.window == window);
        claim.map(|claim| claim.owner.clone())
    }

    /// The windows of the display `display` that other agents work, each with
    /// the agent's name for a message. `made_by` is as in `claim`.
    pub fn worked_by_others(
        &self,
        display: Option<u16>,
        made_by: Makes<'_>,
    ) -> Result<Vec<(WindowHandle, String)>, Error> {
        let held = &self.0.held;
        let files = held.files()?;
        let _door = door(files)?;
        let worked = others(files, display, &[], made_by)?;
        let me = held.told().entry.number;
        let named = |window| match holder(files.folder(), Numbered { display, window }) {
            Some(agent) if agent.number == me => None,
            agent => Some((window, agent_named(agent.as_ref()).0)),
        };
        Ok(worked.into_iter().filter_map(named).collect())
    }

    /// Claims `window` for this session, for as long as it lasts, or until
    /// it says that it has others and not this one (`windows`). `refused`
    /// while another agent works it, or works the window it goes with, and
    /// another error when that cannot be told: in both cases the caller runs
    /// nothing on it, and what the session worked before stays its own.
    /// `kin` is asked only when another agent works some window. `display`
    /// is what `Platform::display_number` answers.
    ///
    /// A claim on a window that closed since, as `made_by` shows, is none,
    /// whoever has it: the handle may be a new window's.
    pub fn claim(
        &self,
        display: Option<u16>,
        window: WindowHandle,
        kin: Kin<'_>,
        made_by: Makes<'_>,
    ) -> Result<(), Error> {
        if let Some(mine) = self.claimed(window) {
            if !mine.closed(made_by(window)) {
                return Ok(());
            }
            self.0
                .held
                .release(self.0.index, |claimed| claimed == window);
        }
        match self.taken(Numbered { display, window }, kin, made_by) {
            Ok(None) => {
                // The list says which windows it has claimed.
                self.say(|_, _| {});
                Ok(())
            }
            Ok(Some(other)) => {
                let refusal = self.refusal(
                    window,
                    Numbered {
                        display,
                        window: other,
                    },
                );
                self.0
                    .held
                    .release(self.0.index, |claimed| claimed == window);
                Err(refusal)
            }
            Err(error) => {
                self.0
                    .held
                    .release(self.0.index, |claimed| claimed == window);
                Err(error.context(
                    "nothing was run, since it cannot be told whether another agent works this \
                     window",
                ))
            }
        }
    }

    /// Takes `window`, or names the window another agent works that keeps
    /// it from being taken: itself, or the one it goes with.
    fn taken(
        &self,
        window: Numbered,
        kin: Kin<'_>,
        made_by: Makes<'_>,
    ) -> Result<Option<WindowHandle>, Error> {
        let Part { held, index } = &*self.0;
        let files = held.files()?;
        let door = door(files)?;
        // One it worked before and has no more is free.
        let has = |me: &mut Doing| me.windows.iter().map(|(window, _)| *window).collect();
        let has: Vec<_> = held.told().part(*index).map(has).unwrap_or_default();
        held.let_go(*index, |claimed| !has.contains(&claimed));
        let Some(lock) = take(files, window, made_by)? else {
            return Ok(Some(window.window));
        };
        let owned_by = {
            let entry = &held.told().entry;
            Owner::new(entry.number, entry.token, made_by(window.window))
        };
        let (_, path) = paths(files.folder(), window);
        let written = files.write(&path, owned_by.to_json().as_bytes(), a_moment());
        written.map_err(|error| failed("writing", &path, &error))?;
        let mut mine = vec![window];
        if let Some(me) = held.told().part(*index) {
            mine.extend(me.claims.iter().map(|claim| claim.window));
        }
        let others = others(files, window.display, &mine, made_by)?;
        if let Some(me) = held.told().part(*index) {
            me.claims.push(Claim {
                window,
                owner: owned_by,
                _lock: lock,
            });
        }
        drop(door);
        // Not at the door: a platform may take its time. Of two agents that
        // claim windows of which one owns the other, the later sees the
        // earlier here.
        goes_with(window.window, others, kin)
    }

    /// Why `window` is not to be worked: an agent works `other`.
    fn refusal(&self, window: WindowHandle, other: Numbered) -> Error {
        let held = &self.0.held;
        let named = held.told().part(self.0.index).and_then(|me| {
            let (_, named) = me.windows.iter().find(|(has, _)| *has == window)?;
            let quoted = |text: &str| quote(text, usize::MAX);
            Some(format!(" {} {}", quoted(&named.app), quoted(&named.title)))
        });
        let named = named.unwrap_or_default();
        let with = if other.window == window {
            String::new()
        } else {
            format!(" goes with the window {}, which", other.window.0)
        };
        let holder = (held.files().ok()).and_then(|files| holder(files.folder(), other));
        let (agent, whom) = agent_named(holder.as_ref());
        Error::new(
            ErrorCode::Refused,
            format!(
                "the window {}{named}{with} is being worked by {agent}; nothing was run. It is \
                 free once {whom} ends or the person stops it; a session that can choose its \
                 window may work another",
                window.0
            ),
        )
    }
}

impl Held {
    /// Frees those of the windows the session `index` works that are
    /// `free`. The files of one that waits at the door in vain stay for the
    /// next claim to clear away, and the lock goes all the same.
    pub(super) fn release(&self, index: usize, free: impl Fn(WindowHandle) -> bool) {
        let is_free = |claim: &Claim| free(claim.window.window);
        let claimed = |part: &mut Doing| part.claims.iter().any(is_free);
        if !self.told().part(index).is_some_and(claimed) {
            return;
        }
        match self.files().and_then(door) {
            Ok(_door) => self.let_go(index, free),
            Err(_) => _ = self.unclaimed(index, free),
        }
    }

    /// Takes the claims on what is `free` from the session `index`.
    fn unclaimed(&self, index: usize, free: impl Fn(WindowHandle) -> bool) -> Vec<Claim> {
        let is_free = |claim: &mut Claim| free(claim.window.window);
        let taken = |part: &mut Doing| part.claims.extract_if(.., is_free).collect();
        self.told().part(index).map(taken).unwrap_or_default()
    }

    /// `release`, at the door.
    fn let_go(&self, index: usize, free: impl Fn(WindowHandle) -> bool) {
        for claim in self.unclaimed(index, free) {
            // The files of that name may be of an agent that took the window
            // after this one (see `take`).
            if let Ok(files) = self.files()
                && owner(files.folder(), claim.window).as_ref() == Some(&claim.owner)
            {
                _ = erase(files.folder(), claim.window);
            }
        }
    }
}
