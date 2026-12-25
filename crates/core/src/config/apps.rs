//! The `[apps]` settings: which apps the agent does not get to see.
//!
//! The rule is kept in one place, `platform::Kept`, through which every
//! window reaches a session or a command. A platform asks `opens` before it
//! starts an app, since it alone knows which program a name starts.
//!
//! The agent can write the config file, so this is no safety rule: it keeps
//! an app out of the agent's sight, not an agent that takes a name off.

use serde::Deserialize;

use crate::error::{Error, ErrorCode};
use crate::text::{fold, printable};

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Apps {
    /// The apps whose windows are not listed, read, pictured or acted on,
    /// and that `open` does not start: each by the name `offhand apps` lists
    /// it under, in letters of either case, with or without `.exe`.
    pub hidden: Vec<String>,
    /// The one app that is not kept out, named as in `hidden`. Empty for
    /// every app.
    pub only: String,
}

impl Apps {
    /// Whether an app may be kept out at all.
    pub fn any(&self) -> bool {
        !self.hidden.is_empty() || !self.only.is_empty()
    }

    /// Whether the agent sees the windows of `app`, the name a window is
    /// listed under. It does not see one whose app the system will not name
    /// while any app is kept out: it may be that one.
    pub fn shows(&self, app: &str) -> bool {
        !self.any() || (!app.trim().is_empty() && self.opens(&[app]))
    }

    /// Whether `name` is one of the hidden apps.
    pub fn hides(&self, name: &str) -> bool {
        self.hidden.iter().any(|hidden| same(name, hidden))
    }

    /// Whether `open` starts the app that goes by all of `names`, as the name
    /// in the list of apps and the file name of its program: when none of
    /// them is hidden and, with `only`, one of them is that app's.
    pub fn opens(&self, names: &[&str]) -> bool {
        !names.iter().any(|name| self.hides(name))
            && (self.only.is_empty() || names.iter().any(|name| same(name, &self.only)))
    }

    /// What `open` of `what` is refused with when `opens` is false. It names
    /// no app but the one that was asked for and the one of `only`.
    pub fn kept_out(&self, what: &str) -> Error {
        let why = if self.only.is_empty() {
            "the setting apps.hidden keeps its app from the agent".to_owned()
        } else {
            let only = printable(&self.only);
            format!("the settings let the agent have the app `{only}` only")
        };
        let what = printable(what);
        let message = format!("`{what}` was not opened: {why}");
        Error::new(ErrorCode::Refused, message)
    }

    pub(super) fn check(&self) -> Result<(), Error> {
        let refused = |why: &str| {
            let message = format!("{why}; name each app as `offhand apps` lists it");
            Err(Error::new(ErrorCode::InvalidConfig, message))
        };
        if self.hidden.iter().any(|name| plain(name).is_empty()) {
            return refused("apps.hidden holds an empty name");
        }
        if !self.only.is_empty() && plain(&self.only).is_empty() {
            return refused("apps.only names no app");
        }
        if self.hides(&self.only) {
            return refused("apps.hidden holds the app that apps.only names");
        }
        Ok(())
    }
}

/// `name` as two of them are compared.
fn plain(name: &str) -> String {
    let folded = fold(name.trim());
    folded.strip_suffix(".exe").unwrap_or(&folded).to_owned()
}

fn same(one: &str, other: &str) -> bool {
    plain(one) == plain(other)
}
