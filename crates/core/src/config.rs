//! Every setting and its default.

use serde::Deserialize;

use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::safety::RiskRules;

/// The config file. A missing key keeps its default; an unknown key is an
/// error, so a typo cannot silently do nothing.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// The mode used when a call names none.
    pub default_mode: Mode,
    pub limits: Limits,
    pub safety: Safety,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Limits {
    /// The most commands one batch may hold.
    pub batch_lines: usize,
    /// The most elements one snapshot prints. At least 1.
    pub snapshot_elements: usize,
    /// The most characters of a name or a value a snapshot prints. At
    /// least 1.
    pub snapshot_text_chars: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            batch_lines: 50,
            snapshot_elements: 500,
            snapshot_text_chars: 80,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Safety {
    /// Words or phrases that make a control risky to press.
    pub risk_words: Vec<String>,
    /// Shortcuts that need approval.
    pub risk_keys: Vec<String>,
    /// Address schemes `open` may use without approval.
    pub open_schemes: Vec<String>,
}

impl Default for Safety {
    fn default() -> Self {
        let words = [
            "send",
            "post",
            "publish",
            "submit",
            "pay",
            "buy",
            "purchase",
            "checkout",
            "check out",
            "place order",
            "order now",
            "subscribe",
            "unsubscribe",
            "transfer",
            "withdraw",
            "delete",
            "remove",
            "erase",
            "discard",
            "empty",
            "uninstall",
            "quit",
            "exit",
            "close",
            "sign out",
            "sign off",
            "log out",
            "log off",
            "logout",
            "shut down",
            "restart",
        ];
        let keys = [
            "alt+f4",
            "ctrl+f4",
            "ctrl+q",
            "ctrl+shift+q",
            "ctrl+w",
            "ctrl+shift+w",
            "meta+q",
            "meta+shift+q",
            "meta+w",
            "meta+shift+w",
            "shift+delete",
            "ctrl+enter",
            "meta+enter",
        ];
        Self {
            risk_words: words.map(str::to_owned).to_vec(),
            risk_keys: keys.map(str::to_owned).to_vec(),
            open_schemes: ["http", "https"].map(str::to_owned).to_vec(),
        }
    }
}

impl Config {
    /// Reads and checks a config file, so a bad value fails here with the
    /// file's name instead of later.
    pub fn from_toml(text: &str) -> Result<Self, Error> {
        let config: Self = toml::from_str(text)
            .map_err(|error| Error::new(ErrorCode::InvalidConfig, error.to_string().trim_end()))?;
        match config.default_mode {
            Mode::DryRun | Mode::Background => {}
            Mode::Drive => {
                return Err(Error::new(
                    ErrorCode::InvalidConfig,
                    "default_mode cannot be drive; drive is chosen per run with --mode drive",
                ));
            }
        }
        for (key, value) in [
            ("limits.snapshot_elements", config.limits.snapshot_elements),
            (
                "limits.snapshot_text_chars",
                config.limits.snapshot_text_chars,
            ),
        ] {
            if value == 0 {
                return Err(Error::new(
                    ErrorCode::InvalidConfig,
                    format!("{key} must be at least 1"),
                ));
            }
        }
        config.risk_rules()?;
        Ok(config)
    }

    pub fn risk_rules(&self) -> Result<RiskRules, Error> {
        RiskRules::new(
            &self.safety.risk_words,
            &self.safety.risk_keys,
            &self.safety.open_schemes,
        )
    }
}
