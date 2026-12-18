//! The risk words and shortcuts that always count. `safety.risk_words` and
//! `safety.risk_keys` add to them and take none away: a setting may tune a
//! rule under Safety in `AGENTS.md` and none turns one off, because the
//! agent that offhand serves can edit the config file.

/// Words or phrases that make a control risky to press.
pub(super) const RISK_WORDS: [&str; 31] = [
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

/// Shortcuts that need approval.
pub(super) const RISK_KEYS: [&str; 13] = [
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

/// The entries of `built_in`, and after them those a config file `added`.
pub(super) fn with(built_in: &[&str], added: &[String]) -> Vec<String> {
    let built_in = built_in.iter().map(|&entry| entry.to_owned());
    built_in.chain(added.iter().cloned()).collect()
}
