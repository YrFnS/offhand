//! The words, shortcuts and addresses the gate treats as risky or safe.

use crate::actions::KeyCombo;
use crate::error::{Error, ErrorCode};
use crate::text::is_invisible;

/// Risk rules, built from the `[safety]` section of the config.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RiskRules {
    words: Vec<String>,
    keys: Vec<KeyCombo>,
    schemes: Vec<String>,
}

impl RiskRules {
    /// `words` are words or phrases such as `send` or `sign out`; `keys` are
    /// shortcuts such as `alt+f4`; `schemes` are the address schemes `open`
    /// may use unasked, such as `https`.
    pub fn new(words: &[String], keys: &[String], schemes: &[String]) -> Result<Self, Error> {
        let words = words
            .iter()
            .map(|word| normalize(word))
            .filter(|word| !word.is_empty())
            .collect();
        let keys = keys
            .iter()
            .map(|key| {
                KeyCombo::parse(key).map_err(|error| {
                    Error::new(
                        ErrorCode::InvalidConfig,
                        format!("risk key `{key}`: {}", error.message),
                    )
                })
            })
            .collect::<Result<_, _>>()?;
        let schemes = schemes
            .iter()
            .map(|scheme| scheme.trim().trim_end_matches([':', '/']).to_lowercase())
            .filter(|scheme| !scheme.is_empty())
            .collect();
        Ok(Self {
            words,
            keys,
            schemes,
        })
    }

    /// Whether a word is left once the entries that hold none are dropped.
    pub(crate) const fn has_words(&self) -> bool {
        !self.words.is_empty()
    }

    /// Whether a shortcut is named.
    pub(crate) const fn has_keys(&self) -> bool {
        !self.keys.is_empty()
    }

    /// The schemes `open` may use unasked, as they are compared: in lower
    /// case, without the colon and the slashes after them.
    pub(crate) fn schemes(&self) -> &[String] {
        &self.schemes
    }

    /// The risk word or phrase that `label` contains as whole words.
    pub fn risky_word(&self, label: &str) -> Option<&str> {
        let label = format!(" {} ", normalize(label));
        self.words
            .iter()
            .find(|word| label.contains(&format!(" {word} ")))
            .map(String::as_str)
    }

    pub fn risky_key(&self, combo: &KeyCombo) -> bool {
        self.keys.contains(combo)
    }

    /// True when `what` may open unasked: an address with an allowed scheme,
    /// or a bare app name. A path, a file name, or text a shell would expand
    /// is neither.
    pub fn opens_freely(&self, what: &str) -> bool {
        match what.split_once(':') {
            Some((scheme, rest)) => {
                !rest.is_empty()
                    && self
                        .schemes
                        .iter()
                        .any(|allowed| allowed.eq_ignore_ascii_case(scheme))
            }
            None => !what.trim().is_empty() && !what.contains(['/', '\\', '.', '~', '%', '$']),
        }
    }
}

/// Lower-case words joined by single spaces. Punctuation is dropped, and so
/// are characters that take no space, which could split a word unseen.
fn normalize(text: &str) -> String {
    let visible: String = text.chars().filter(|c| !is_invisible(*c)).collect();
    visible
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}
