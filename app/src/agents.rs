//! What `offhand agents --json` says of each agent.

use serde::Deserialize;

use crate::text;

/// The `data` of `offhand agents --json`.
#[derive(Deserialize)]
pub struct Agents {
    pub agents: Vec<Agent>,
    /// Why this may not be the whole list: offhand could not read where the
    /// config file keeps the agents, and an agent may be at work elsewhere.
    #[serde(default)]
    pub warning: Option<String>,
}

/// Of an agent whose entry offhand cannot read, all but the number and the
/// id is None.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Agent {
    pub number: u32,
    /// What `offhand stop --id` takes. It must be said, if only as null: an
    /// offhand that has none is one this window cannot stop agents by.
    #[serde(rename = "id", deserialize_with = "Option::deserialize")]
    session: Option<String>,
    /// The id of its process: how a task this window started is found.
    pub process: Option<u32>,
    pub client: Option<String>,
    pub desktop: Option<Desktop>,
    pub window: Option<AppWindow>,
    /// Those it has beside that one, on either desktop.
    #[serde(default)]
    pub other_windows: Vec<AppWindow>,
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
    Both,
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
    /// Tells this session from every other that had or gets its number.
    /// Empty when offhand names none: it cannot be stopped by itself then.
    pub fn id(&self) -> &str {
        self.session.as_deref().unwrap_or_default()
    }

    /// Whether this is the agent `number` that had the `id`.
    pub fn is(&self, number: &str, id: &str) -> bool {
        self.number.to_string() == number && self.id() == id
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
