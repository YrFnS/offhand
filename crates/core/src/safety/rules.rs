//! The words, shortcuts and addresses the gate treats as risky or safe.

use crate::actions::KeyCombo;
use crate::error::{Error, ErrorCode};
use crate::perception::{Element, Role};
use crate::platform::OpenTarget;
use crate::text::is_invisible;

/// The Arabic "and", which is written as one word with the word after it, as
/// in "save and send".
const AND: char = 'و';

/// Built-in words and phrases, by where in a control's name they count.
pub(crate) struct NameWords {
    /// What a reason calls each of them; None for the word itself. The
    /// window that asks on Linux draws no Arabic letter, and a short name
    /// leaves room in a question for the rest of it.
    pub shown: Option<&'static str>,
    /// Anywhere.
    pub within: &'static [&'static str],
    /// Where the name begins, and after "and" in Arabic.
    pub first: &'static [&'static str],
    /// Where the name says nothing else but an amount.
    pub alone: &'static [&'static str],
}

impl NameWords {
    pub const NONE: Self = Self {
        shown: None,
        within: &[],
        first: &[],
        alone: &[],
    };
}

/// A word as `normalize` writes it, and as a reason names it.
type Entry = (String, String);

/// What the gate looks for in a control's name: the lists of `NameWords`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Names {
    within: Vec<Entry>,
    first: Vec<Entry>,
    alone: Vec<Entry>,
}

impl Names {
    fn add(&mut self, words: &NameWords) {
        self.within.extend(entries(words.within, words.shown));
        self.first.extend(entries(words.first, words.shown));
        self.alone.extend(entries(words.alone, words.shown));
    }

    /// What a reason calls the entry that `name` has, as whole words.
    fn find(&self, name: &str) -> Option<&str> {
        let spaced = format!(" {} ", normalize(name));
        let joined = |word: &str| spaced.contains(&format!(" {AND}{word} "));
        let after = |word: &str| spaced.strip_prefix(&format!(" {word} "));
        let within = |(word, _): &&Entry| spaced.contains(&format!(" {word} ")) || joined(word);
        let first = |(word, _): &&Entry| after(word).is_some() || joined(word);
        let alone = |(word, _): &&Entry| {
            after(word).is_some_and(|rest| rest.is_empty() || begins_with_amount(rest))
        };
        let found = self.within.iter().find(within);
        found
            .or_else(|| self.first.iter().find(first))
            .or_else(|| self.alone.iter().find(alone))
            .map(|(_, shown)| shown.as_str())
    }
}

/// An entry for each of `words` that `normalize` leaves something of, which
/// a reason calls `shown`, or else as `normalize` writes it.
fn entries<S: AsRef<str>>(words: &[S], shown: Option<&str>) -> impl Iterator<Item = Entry> {
    let words = words.iter().map(|word| normalize(word.as_ref()));
    let words = words.filter(|word| !word.is_empty());
    words.map(move |word| (word.clone(), shown.map_or(word, str::to_owned)))
}

/// True when `rest` begins with a number, or with one that a currency is
/// written before: words of three letters at most, as `IQD` and the two of
/// `د.ع` are.
fn begins_with_amount(rest: &str) -> bool {
    let short = |word: &&str| word.chars().count() <= 3 && !word.contains(char::is_numeric);
    let mut words = rest.split_whitespace().skip_while(short);
    words
        .next()
        .is_some_and(|word| word.starts_with(char::is_numeric))
}

/// Risk rules, built from the `[safety]` section of the config.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RiskRules {
    risky: Names,
    card: Names,
    keys: Vec<KeyCombo>,
    schemes: Vec<String>,
}

impl RiskRules {
    /// `words` are words or phrases such as `send` or `sign out`; `keys` are
    /// shortcuts such as `alt+f4`; `schemes` are the address schemes `open`
    /// may use unasked, such as `https`.
    pub fn new(words: &[String], keys: &[String], schemes: &[String]) -> Result<Self, Error> {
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
            risky: Names {
                within: entries(words, None).collect(),
                ..Names::default()
            },
            card: Names::default(),
            keys,
            schemes,
        })
    }

    /// These rules, and the built-in ones no setting lists: `risky` words
    /// make a control risky to press, and `card` words name a field for the
    /// details of a payment card. `meanings` says what a reason calls a word
    /// of these rules.
    pub(crate) fn built_in(
        mut self,
        risky: &[NameWords],
        card: &NameWords,
        meanings: &[(&str, &str)],
    ) -> Self {
        for (word, meaning) in meanings {
            let word = normalize(word);
            for (own, shown) in &mut self.risky.within {
                if *own == word {
                    *shown = (*meaning).to_owned();
                }
            }
        }
        // The built-in ones are looked for first.
        let mut names = Names::default();
        risky.iter().for_each(|words| names.add(words));
        names.within.append(&mut self.risky.within);
        self.risky = names;
        self.card.add(card);
        self
    }

    /// How many characters the longest risk word or phrase has, as a reason
    /// names it.
    pub(crate) fn longest_word(&self) -> usize {
        let Names {
            within,
            first,
            alone,
        } = &self.risky;
        let all = within.iter().chain(first).chain(alone);
        all.map(|(_, shown)| shown.chars().count())
            .max()
            .unwrap_or(0)
    }

    /// The schemes `open` may use unasked, as they are compared: in lower
    /// case, without the colon and the slashes after them.
    pub(crate) fn schemes(&self) -> &[String] {
        &self.schemes
    }

    /// What a reason calls the risk word or phrase that `label` contains as
    /// whole words.
    pub fn risky_word(&self, label: &str) -> Option<&str> {
        self.risky.find(label)
    }

    /// Why text for `element` is asked about whatever it says, and hidden
    /// from the question. A password field is one the app marks as such. A
    /// field for a payment card is known by its name alone, so it must be a
    /// control that text goes into: a document or a button may be called
    /// the same.
    pub(crate) fn secret_field(&self, element: &Element) -> Option<&'static str> {
        let takes_text = !element.capabilities.chosen
            && match element.role {
                Role::TextField | Role::ComboBox | Role::Other => true,
                Role::Button
                | Role::Link
                | Role::CheckBox
                | Role::RadioButton
                | Role::List
                | Role::ListItem
                | Role::Menu
                | Role::MenuItem
                | Role::Tab
                | Role::TreeItem
                | Role::Slider
                | Role::Window
                | Role::Dialog
                | Role::Group
                | Role::Text
                | Role::Image
                | Role::Document => false,
            };
        if element.state.password {
            Some("types into a password field")
        } else if takes_text && self.card.find(&element.name).is_some() {
            Some("types into a field for card details")
        } else {
            None
        }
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
            OpenTarget::App(_) => target.plain_name(),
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
/// Arabic is compared as people write it, with or without its vowel marks,
/// its hamzas and the dots of its last letter.
fn normalize(text: &str) -> String {
    let written = |c: &char| !is_invisible(*c) && !is_arabic_mark(*c);
    let plain: String = text.chars().filter(written).map(plain_arabic).collect();
    plain
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

/// True for an Arabic vowel mark, and for the stroke that only stretches a
/// word.
const fn is_arabic_mark(c: char) -> bool {
    matches!(c, '\u{0640}' | '\u{064b}'..='\u{0655}')
}

/// `c`, or for an Arabic letter that is often written as another, that one.
const fn plain_arabic(c: char) -> char {
    match c {
        // Alef with madda, with hamza above and with hamza below.
        '\u{0622}' | '\u{0623}' | '\u{0625}' => '\u{0627}',
        // Alef maksura and the Persian yeh as yeh, the Persian kaf as kaf, and
        // teh marbuta as heh.
        '\u{0649}' | '\u{06cc}' => '\u{064a}',
        '\u{06a9}' => '\u{0643}',
        '\u{0629}' => '\u{0647}',
        other => other,
    }
}
