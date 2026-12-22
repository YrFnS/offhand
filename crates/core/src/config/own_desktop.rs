//! The `[own_desktop]` settings: which packaged apps `open` may start on
//! the agent's own desktop.
//!
//! A packaged app that is an ordinary desktop program can be started there
//! as a classic app is. Among those of a computer are the person's own
//! assistants, the link to their phone and their notes, and what each does
//! on a desktop of its own was not seen. So only those a file names start.
//!
//! The agent can write the config file, so this is no safety rule: it keeps
//! out an app nobody thought of, not an agent that adds one.

use serde::Deserialize;

use crate::error::{Error, ErrorCode};
use crate::text::printable;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OwnDesktop {
    /// The packages whose apps `open` may start on the agent's own desktop,
    /// each by its name as `Get-AppxPackage` gives it, in letters of either
    /// case. An app of any other package is refused there, and so is a
    /// Store app of a package named here, which Windows starts itself, on
    /// the person's desktop. None refuses every packaged app.
    pub packaged_apps: Vec<String>,
}

impl Default for OwnDesktop {
    fn default() -> Self {
        Self {
            // The one that was run there: it opened there, showed nothing on
            // the person's desktop and ended with the agent's.
            packaged_apps: vec!["Microsoft.Paint".to_owned()],
        }
    }
}

impl OwnDesktop {
    /// Fails for a text that no package can be called, such as an empty one
    /// or a package's full name, which would let nothing start and not say
    /// so. It reads nothing on the machine.
    pub(super) fn check(&self) -> Result<(), Error> {
        let in_name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-');
        let is_name = |text: &String| !text.is_empty() && text.chars().all(in_name);
        match self.packaged_apps.iter().find(|text| !is_name(text)) {
            None => Ok(()),
            Some(other) => Err(Error::new(
                ErrorCode::InvalidConfig,
                format!(
                    "own_desktop.packaged_apps holds `{}`, and each must be the name of a \
                     package as `Get-AppxPackage` gives it, of letters, digits, `.` and `-`: \
                     `Microsoft.Paint`",
                    printable(other)
                ),
            )),
        }
    }
}
