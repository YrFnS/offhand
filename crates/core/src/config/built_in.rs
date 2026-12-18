//! The risk words and shortcuts offhand comes with, in two kinds. The fixed
//! ones name what Safety in `AGENTS.md` makes wait for a person: sending,
//! paying and deleting. They always count, and no setting takes one away,
//! because the agent that offhand serves can edit the config file. The
//! default ones are the values of `safety.risk_words` and
//! `safety.risk_keys` when a file does not set them: a file that sets one
//! replaces that list, and the fixed entries count beside it.

/// Words or phrases that always make a control risky to press.
pub(super) const FIXED_WORDS: [&str; 19] = [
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
    "transfer",
    "withdraw",
    "delete",
    "remove",
    "erase",
    "discard",
    "empty",
];

/// `safety.risk_words` when a config file does not set it.
pub(super) const DEFAULT_WORDS: [&str; 12] = [
    "unsubscribe",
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

/// Shortcuts that always need approval.
pub(super) const FIXED_KEYS: [&str; 3] = ["shift+delete", "ctrl+enter", "meta+enter"];

/// `safety.risk_keys` when a config file does not set it.
pub(super) const DEFAULT_KEYS: [&str; 10] = [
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
];

/// The `fixed` entries, and after them those of the `setting`.
pub(super) fn with(fixed: &[&str], setting: &[String]) -> Vec<String> {
    let fixed = fixed.iter().map(|&entry| entry.to_owned());
    fixed.chain(setting.iter().cloned()).collect()
}
