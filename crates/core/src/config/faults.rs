//! A config file with an error in it: what the error says, and the one
//! setting that is read from such a file all the same.

use serde::Deserialize;

use super::{Agents, Config};
use crate::error::{Error, ErrorCode};
use crate::text::shorten;

/// The most characters of the line at fault an error repeats.
const LINE_CHARS: usize = 80;

/// The one table `agents_in` reads. Every other key is passed over.
#[derive(Default, Deserialize)]
#[serde(default)]
struct AgentsOnly {
    agents: Agents,
}

impl Config {
    /// The `[agents]` settings of a file that `from_toml` refuses, so that
    /// `offhand stop` finds the agents that share its folder. None when the
    /// file is no TOML, or when these settings are what is wrong with it.
    pub fn agents_in(text: &str) -> Option<Agents> {
        let agents = toml::from_str::<AgentsOnly>(text).ok()?.agents;
        agents.check().is_ok().then_some(agents)
    }
}

/// `error` of the file `text` on one line, since a command prints a message
/// so: the parser's own drawing of the place takes five.
pub(super) fn refused(error: &toml::de::Error, text: &str) -> Error {
    let message = match error.span() {
        Some(span) => {
            let before = text.get(..span.start).unwrap_or(text);
            let start = before.rfind('\n').map_or(0, |at| at + 1);
            let (line, column) = (
                before.matches('\n').count(),
                before[start..].chars().count(),
            );
            let at = text[start..].lines().next().unwrap_or_default().trim();
            let at = shorten(at, LINE_CHARS);
            let message = error.message();
            format!(
                "line {}, column {}, at `{at}`: {message}",
                line + 1,
                column + 1
            )
        }
        None => error.to_string(),
    };
    let lines: Vec<&str> = message.lines().map(str::trim).collect();
    Error::new(ErrorCode::InvalidConfig, lines.join(" "))
}
