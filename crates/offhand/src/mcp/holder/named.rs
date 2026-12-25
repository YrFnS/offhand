//! The server's session under a name, so that a later server goes on with it:
//! the `session` of `observe`, and what `status` says of names.
//!
//! What another process finds is said in core's `agents::named`. It is written
//! after each call that can change it, since a server may be ended at any
//! moment. A session on the agent's own desktop has no name: its windows end
//! with the server. Neither has a dry run, which is in no list of agents.

use offhand_core::agents::{Left, Session as Listed};
use offhand_core::desktop::Desktop;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Filter;
use offhand_core::platform::{Platform, Window};
use serde_json::{Value, json};

use super::Holder;
use super::stopped::Stopped;
use crate::agents::KEPT_OUT;
use crate::args::Pick;

fn refused(why: &str) -> Error {
    Error::new(ErrorCode::Refused, why)
}

/// Those of the windows `left` that are there now, the current one first.
fn still_there(platform: &mut dyn Platform, left: &Left) -> Result<Vec<Window>, Error> {
    if !left.is_of(platform.display_number()) {
        return Err(refused(
            "the windows of that session are on another display than the one this server has",
        ));
    }
    let handles = left.windows(&mut |window| platform.made_by(window));
    let there = platform.windows()?;
    let same = |handle| {
        let mut there = there.iter();
        let window = there.find(|window| window.handle == handle && left.knows(window));
        window.map(|window| Window {
            focused: false,
            ..window.clone()
        })
    };
    Ok(handles.into_iter().filter_map(same).collect())
}

impl Holder {
    /// `observe`, and with a `session` the server's session goes by that name
    /// from here on. When an earlier process left one of that name whose
    /// windows are not all closed, this one goes on with it: with its windows,
    /// of which the one it was in last is read when `pick` names none, and
    /// with the lines it had taken up. Only a session that has no window yet
    /// can.
    pub fn observe_as(
        &mut self,
        platform: &mut dyn Platform,
        (session, pick): (Option<&str>, &Pick),
        filter: &Filter,
    ) -> Result<(u64, String, Value), Error> {
        let has = |name: &str| self.named.as_ref().is_some_and(|named| named.is(name));
        let Some(asked) = session.filter(|name| !has(name)) else {
            let read = self.observe(platform, pick, filter);
            self.leaves(platform);
            return read;
        };
        self.running()?;
        if let Some(named) = &self.named {
            return Err(refused(&format!(
                "this server has one session, and it goes by the name `{}`",
                named.as_str()
            )));
        }
        let seat = match (&self.seat, self.own.desktop) {
            (Some(seat), Desktop::Person) => seat,
            (_, Desktop::Own) => {
                return Err(refused(
                    "a session on the agent's own desktop has no name to come back to: its \
                     windows end with the server; one on the person's desktop can have one",
                ));
            }
            (None, Desktop::Person) => {
                return Err(refused(
                    "a session that never acts is in no list, and has no name",
                ));
            }
        };
        let (name, left) = seat.takes_name(asked)?;
        let windows = match &left {
            Some(left) => still_there(platform, left)?,
            None => Vec::new(),
        };
        if self.bound.is_some() && !windows.is_empty() {
            return Err(refused(
                "an earlier session of that name can be gone on with, and this one has a window \
                 already; name it in the first `observe` of a server, or give this one another \
                 name",
            ));
        }
        let last = windows.first().map(|window| Pick::Handle(window.handle));
        let pick = match (pick, &last) {
            (Pick::Keyboard, Some(last)) => last,
            _ => pick,
        };
        let (number, text, mut data) = self.observe(platform, pick, filter)?;
        let goes_on = !windows.is_empty();
        let lines = left.filter(|_| goes_on).map_or(0, |left| left.lines);
        self.side.goes_on_from(lines);
        if let Some(bound) = &mut self.bound {
            for window in windows {
                if bound.session.may_have(window.handle).is_ok()
                    && bound.handle() != Some(window.handle)
                {
                    bound.session.names(window);
                }
            }
        }
        let said = if goes_on {
            format!(
                "session {} goes on where an earlier server left it, with {lines} lines taken \
                 up; what was read before counts no more",
                name.as_str()
            )
        } else {
            format!("session {}, a new one", name.as_str())
        };
        data["session"] = json!({ "name": name.as_str(), "goes_on": goes_on });
        self.named = Some(name);
        self.leaves(platform);
        Ok((number, format!("{said}\n{text}"), data))
    }

    /// Notes what a later process would go on with, for a session that has a
    /// name.
    pub(super) fn leaves(&mut self, platform: &mut dyn Platform) {
        let (Some(named), Some(bound)) = (&mut self.named, &self.bound) else {
            return;
        };
        let display = platform.display_number();
        let windows = bound.session.windows();
        let made_by = &mut |window| platform.made_by(window);
        // One that cannot be written is tried again after the next call.
        _ = named.leaves(Left::new(display, &windows, made_by, self.side.lines()));
    }

    /// A session that the person stopped is over, and so is its name.
    pub(super) fn ends_with_a_stop(&mut self) {
        if let Some(Stopped::Person | Stopped::Outside) = self.stopped()
            && let Some(named) = self.named.take()
        {
            named.ends();
        }
    }

    /// The other sessions with a name, for `status`. None where nobody can
    /// say.
    pub(super) fn others_named(&mut self, platform: &mut dyn Platform) -> Vec<Listed> {
        let display = platform.display_number();
        let seat = self
            .seat
            .as_ref()
            .filter(|_| self.own.desktop == Desktop::Person);
        let names = seat.map(|seat| seat.names(display, &mut |window| platform.made_by(window)));
        let mut names = names.and_then(Result::ok).unwrap_or_default();
        names.retain(|one| !self.named.as_ref().is_some_and(|named| named.is(&one.name)));
        names
    }

    /// The lines of `status` about names: this session's, and `others`.
    pub(super) fn names_said(&self, others: &[Listed]) -> String {
        let own = self.named.as_ref();
        let own = own.map(|named| format!("session {}\n", named.as_str()));
        let one = |session: &Listed| {
            // Another session's settings may let it have an app that these
            // keep out.
            let app = if self.apps.shows(&session.app) {
                offhand_core::text::printable(&session.app)
            } else {
                KEPT_OUT.trim_matches(['(', ')']).to_owned()
            };
            let in_use = if session.in_use {
                ", in use by another offhand"
            } else {
                ""
            };
            format!("{} ({app}{in_use})", session.name)
        };
        let others: Vec<String> = others.iter().map(one).collect();
        let others = (!others.is_empty()).then(|| {
            let all = others.join(", ");
            format!("sessions by name, for `session` of the first observe: {all}\n")
        });
        own.into_iter().chain(others).collect()
    }
}
