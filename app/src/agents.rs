//! What `offhand agents --json` says of each agent.

use serde::Deserialize;

use crate::text;

/// The `data` of `offhand agents --json`.
#[derive(Deserialize)]
pub struct Agents {
    pub agents: Vec<Agent>,
}

/// Of an agent whose entry offhand cannot read, all but the number is None.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Agent {
    pub number: u32,
    process: Option<u32>,
    pub client: Option<String>,
    pub desktop: Option<Desktop>,
    pub window: Option<AppWindow>,
    pub state: Option<State>,
    /// Unix seconds.
    pub started: Option<u64>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Desktop {
    /// The agent's own, which the person does not see.
    Own,
    Person,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct AppWindow {
    pub app: String,
    pub title: String,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Ready,
    Working,
    Paused,
    Stopped,
}

impl Agent {
    /// Tells this agent from a later one that got its number. It is the
    /// number alone while nothing more is known.
    pub fn id(&self) -> String {
        match (self.process, self.started) {
            (Some(process), Some(started)) => format!("{}/{process}/{started}", self.number),
            _ => self.number.to_string(),
        }
    }

    /// Whether this is the agent `number` that had the `id`, as far as one
    /// can tell: an entry that could not be read then or now says nothing
    /// against it.
    pub fn is(&self, number: &str, id: &str) -> bool {
        let own = self.id();
        self.number.to_string() == number && (own == id || own == number || id == number)
    }
}

/// Text from outside as one plain line: without the characters that hide or
/// reorder it, and cut to `longest` characters.
pub fn plain(said: &str, longest: usize) -> String {
    let line: String = said
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|&c| !text::is_unprintable(c) && !text::is_invisible(c))
        .collect();
    text::shorten(line.trim(), longest)
}

#[cfg(test)]
#[path = "agents_tests.rs"]
mod tests;
