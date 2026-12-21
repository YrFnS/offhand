//! The words, shortcuts and addresses the gate treats as risky or safe.

use crate::actions::KeyCombo;
use crate::error::{Error, ErrorCode};
use crate::platform::OpenTarget;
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

    /// How many characters the longest risk word or phrase has, as a reason
    /// names it.
    pub(crate) fn longest_word(&self) -> usize {
        let lengths = self.words.iter().map(|word| word.chars().count());
        lengths.max().unwrap_or(0)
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

    /// True when `what` may open unasked: an address with an allowed scheme
    /// that names a host or one mailbox, as `https://example.com` and
    /// `mailto:sam@example.com` do, or a bare app name. A path, a file name,
    /// or text a shell would expand is neither, and neither is text `open`
    /// refuses. Any other address is asked about, in an allowed scheme too:
    /// what follows its colon may be anything to the scheme's app.
    ///
    /// What `what` is, `OpenTarget::of` says, which also makes what the
    /// platform is handed, and which of the two kinds an address is,
    /// `OpenTarget::plain_scheme` says: the gate has no reading of its own,
    /// so it cannot take for an address what is opened as something else.
    pub fn opens_freely(&self, what: &str) -> bool {
        let Ok(target) = OpenTarget::of(what) else {
            return false;
        };
        match &target {
            OpenTarget::Address(_) => target.plain_scheme().is_some_and(|scheme| {
                let allowed = |allowed: &String| allowed.eq_ignore_ascii_case(scheme);
                self.schemes.iter().any(allowed)
            }),
            OpenTarget::Folder(_) => false,
            // A colon in a name was asked about before one reading served
            // the gate and the platform, and still is.
            OpenTarget::App(name) => !name.contains(['.', '~', '%', '$', ':']),
        }
    }

    /// True when `address`, which a page says is its own, is one `open`
    /// may go to without approval: an address, and not text that `open`
    /// would read as an app's name or a folder. Posted keys go to an
    /// element of such a page only: a browser's own pages, its developer
    /// tools and a file it shows are documents too, and none of them has
    /// such an address. Only the scheme and the host are judged: the path
    /// and the query of a page hold characters `open` takes from nobody.
    pub fn page_takes_keys(&self, address: &str) -> bool {
        let origin = address.split_once("://").map_or(address, |(scheme, rest)| {
            let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
            &address[..scheme.len() + "://".len() + host.len()]
        });
        matches!(OpenTarget::of(origin), Ok(OpenTarget::Address(_))) && self.opens_freely(origin)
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
