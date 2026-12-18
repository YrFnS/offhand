//! The check to run before any other test starts Edge, and again on every
//! newer Edge: does a profile that `apps::edge` made stay without an
//! account? Without the flags `apps::edge` passes, Edge signs a new profile
//! in to the Microsoft account of the person logged on to Windows.
//!
//! `cargo test -p offhand-windows --test foreground canary:: -- --ignored --nocapture`
//!
//! It reads the two files a Chromium profile keeps its account in, and
//! prints of them the names of keys and whether each holds something:
//! never a value.

use std::collections::BTreeMap;
use std::fs;
use std::thread::sleep;
use std::time::Duration;

use crate::apps;

/// How long Edge runs before its profile is read: longer than the 10
/// seconds Chromium is said to take to write a changed setting to its
/// file, which nothing here checks.
const SETTLED: Duration = Duration::from_secs(15);

/// The keys that hold an account once a profile is signed in: in
/// `Local State` the profile's entry, in `Preferences` the account list.
const ACCOUNT: [&str; 10] = [
    "account_info",
    "accounts_metadata_dict",
    "is_consented_primary_account",
    "gaia_id",
    "gaia_name",
    "user_name",
    "last_username",
    "edge_account_cid",
    "edge_account_oid",
    "edge_account_first_name",
];
/// A key whose name holds one of these is printed, for a person to judge a
/// newer Edge by.
const RELATED: [&str; 4] = ["account", "gaia", "signin", "user_name"];
/// Written with every profile, signed in or not: without it the file says
/// nothing either way.
const ALWAYS: &str = "info_cache";

/// Every key of the JSON `text`, at any depth, with whether any of its
/// occurrences holds something: not an empty string, list or object, and
/// not false, null or zero.
fn keys(text: &str) -> BTreeMap<String, bool> {
    let bytes = text.as_bytes();
    let skip = |mut at: usize| {
        while bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
            at += 1;
        }
        at
    };
    let mut found = BTreeMap::new();
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] != b'"' {
            at += 1;
            continue;
        }
        let start = at + 1;
        at = start;
        while at < bytes.len() && bytes[at] != b'"' {
            // An escaped character, such as a quote inside the string.
            at += if bytes[at] == b'\\' { 2 } else { 1 };
        }
        let end = at.min(bytes.len());
        at = skip(end + 1);
        if bytes.get(at) != Some(&b':') {
            continue;
        }
        let value = skip(at + 1);
        let next = |offset: usize| bytes.get(skip(value + offset)).copied();
        let empty = match bytes.get(value).copied() {
            Some(b'"') => bytes.get(value + 1) == Some(&b'"'),
            Some(b'[') => next(1) == Some(b']'),
            Some(b'{') => next(1) == Some(b'}'),
            Some(b'0') => !matches!(bytes.get(value + 1), Some(b'.' | b'0'..=b'9')),
            Some(b'f' | b'n') | None => true,
            Some(_) => false,
        };
        let key = String::from_utf8_lossy(&bytes[start..end]).into_owned();
        *found.entry(key).or_default() |= !empty;
    }
    found
}

/// Some(true) when the keys of a profile's files show an account,
/// Some(false) when they show none, None when they cannot tell.
fn signed_in(
    local_state: &BTreeMap<String, bool>,
    preferences: &BTreeMap<String, bool>,
) -> Option<bool> {
    if !local_state.contains_key(ALWAYS) || preferences.is_empty() {
        return None;
    }
    let holds =
        |keys: &BTreeMap<String, bool>| ACCOUNT.iter().any(|key| keys.get(*key) == Some(&true));
    Some(holds(local_state) || holds(preferences))
}

#[test]
fn an_account_is_told_from_the_names_of_keys() {
    let none =
        keys(r#"{"profile":{"info_cache":{"Default":{"gaia_id":"","user_name":"","n":0}}}}"#);
    assert_eq!(none.get("gaia_id"), Some(&false));
    assert_eq!(none.get("info_cache"), Some(&true));
    let fresh = keys(r#"{"account_info":[ ],"signin":{"allowed":true},"a\"b":"x","z":0.5}"#);
    assert_eq!(fresh.get("account_info"), Some(&false));
    assert_eq!(
        (fresh.get("a\\\"b"), fresh.get("z")),
        (Some(&true), Some(&true))
    );
    assert_eq!(signed_in(&none, &fresh), Some(false));

    let account = keys(r#"{"account_info":[{"email":"someone"}]}"#);
    assert_eq!(signed_in(&none, &account), Some(true));
    let named = keys(r#"{"info_cache":{"Default":{"user_name":"someone"}}}"#);
    assert_eq!(signed_in(&named, &fresh), Some(true));
    // A file that is missing, or not a profile's, says nothing.
    assert_eq!(signed_in(&keys(""), &fresh), None);
    assert_eq!(signed_in(&none, &keys("")), None);
}

#[test]
#[ignore = "starts Edge on a profile of its own on the real desktop"]
fn a_new_profile_of_edge_stays_without_an_account() {
    let _alone = crate::alone();
    let page = "<!doctype html><title>offhand canary</title><p>Nothing to see.</p>";
    let edge = match apps::edge(page) {
        Ok(edge) => edge,
        Err(why) => return println!("NOT VERIFIED: Edge was not started: {why}"),
    };
    let profile = edge.profile().expect("the window is Edge's");
    sleep(SETTLED);
    let read = |file: &str| keys(&fs::read_to_string(profile.join(file)).unwrap_or_default());
    let (local_state, preferences) = (read("Local State"), read("Default/Preferences"));
    // Stopped, and its folder removed, before anything is judged.
    drop(edge);

    for (file, keys) in [("Local State", &local_state), ("Preferences", &preferences)] {
        let related = |(key, _): &(&String, &bool)| RELATED.iter().any(|part| key.contains(part));
        let shown =
            |(key, set): (&String, &bool)| format!("{key}={}", if *set { "set" } else { "empty" });
        let related: Vec<String> = keys.iter().filter(related).map(shown).collect();
        println!(
            "{file}: {} keys; of an account: {}",
            keys.len(),
            related.join(" ")
        );
    }
    match signed_in(&local_state, &preferences) {
        Some(false) => println!("RAN: after {SETTLED:?} the new profile holds no account"),
        Some(true) => panic!("Edge signed the new profile in: start no browser from these tests"),
        None => panic!("the profile's files do not say whether it is signed in: start no browser"),
    }
}
