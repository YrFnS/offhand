//! The `[actions]` settings.

use serde::Deserialize;

/// What a command does when its line leaves a choice open.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Actions {
    /// How many wheel notches a `scroll` that names no amount turns. At
    /// least 1.
    pub scroll_amount: u32,
}

impl Default for Actions {
    fn default() -> Self {
        Self { scroll_amount: 3 }
    }
}
