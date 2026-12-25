//! The key store, asked over a bus of a test's own. The store there holds what
//! a test puts in it, and asks its person as one does.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use offhand_core::error::ErrorCode;
use zbus::message::Message;
use zbus::wire::{ObjectPath, OwnedObjectPath};
use zbus::{OwnedVariant, Variant};

use crate::bus::Bus;
use crate::bus_tests::{Fake, LIMIT, back, member, refuse};
use crate::key_store::KeyStore;

const KEYRING: &str = "/org/freedesktop/secrets/collection/login";
const ASKS: &str = "/org/freedesktop/secrets/prompt/1";

#[derive(Default)]
struct Held {
    /// Each item by its path, with its attributes and its secret.
    items: Vec<(String, HashMap<String, String>, Vec<u8>)>,
    /// How many were ever made.
    made: usize,
    locked: bool,
    /// Whether the person opens it when they are asked.
    opens: bool,
    /// The store has no keyring to put an item in.
    empty: bool,
}

type Store = Arc<Mutex<Held>>;

fn path(text: &str) -> ObjectPath<'_> {
    ObjectPath::try_from(text).unwrap()
}

type Made = (
    HashMap<String, OwnedVariant>,
    (OwnedObjectPath, Vec<u8>, Vec<u8>, String),
    bool,
);

fn answer(held: &mut Held, call: &Message) -> Option<Message> {
    let at = call.header().path().map(ToString::to_string).unwrap();
    let body = call.body();
    let locked = "org.freedesktop.Secret.Error.IsLocked";
    let asks = if held.locked { path(ASKS) } else { path("/") };
    match member(call).as_str() {
        // The bus answers it as it does for each name.
        "GetNameOwner" => None,
        "OpenSession" => {
            let (cipher, _): (String, OwnedVariant) = body.deserialize().unwrap();
            assert_eq!(cipher, "plain");
            back(call, &(Variant::from(""), path("/session")))
        }
        "ReadAlias" => back(call, &path(if held.empty { "/" } else { KEYRING })),
        "Get" => back(call, &Variant::from(held.locked)),
        "SearchItems" => {
            let wanted: HashMap<String, String> = body.deserialize().unwrap();
            let fits = held.items.iter().filter(|(_, own, _)| *own == wanted);
            let found: Vec<ObjectPath<'_>> = fits.map(|(at, ..)| path(at)).collect();
            let none = Vec::<ObjectPath<'_>>::new();
            if held.locked {
                back(call, &(none, found))
            } else {
                back(call, &(found, none))
            }
        }
        "Unlock" => back(call, &(Vec::<ObjectPath<'_>>::new(), asks)),
        "Prompt" => {
            assert_eq!(at, ASKS);
            held.locked &= !held.opens;
            back(call, &())
        }
        _ if held.locked => refuse(call, locked),
        "CreateItem" => {
            assert_eq!(at, KEYRING);
            let (properties, (_, _, secret, _), replaces): Made = body.deserialize().unwrap();
            assert!(replaces);
            let named = properties["org.freedesktop.Secret.Item.Attributes"].try_clone();
            let named = HashMap::<String, String>::try_from(named.unwrap()).unwrap();
            held.items.retain(|(_, own, _)| *own != named);
            held.made += 1;
            let made = format!("{KEYRING}/made/{}", held.made);
            held.items.push((made.clone(), named, secret));
            back(call, &(path(&made), path("/")))
        }
        "GetSecret" => {
            let (_, _, secret) = held.items.iter().find(|(own, ..)| *own == at)?;
            let secret = (path("/session"), Vec::<u8>::new(), secret, "text/plain");
            back(call, &(secret,))
        }
        "Delete" => {
            held.items.retain(|(own, ..)| *own != at);
            back(call, &path("/"))
        }
        other => panic!("{other} was called"),
    }
}

/// The store of `test` that holds `held`, and offhand's way to it.
fn store(test: &str, held: Held) -> (Fake, Store, KeyStore) {
    let held: Store = Arc::new(Mutex::new(held));
    let of = Arc::clone(&held);
    let bus = Fake::start(test, move |call| answer(&mut of.lock().unwrap(), call));
    let opened = Bus::open(&bus.door(), LIMIT * 10).unwrap();
    let store = KeyStore::on(opened, Duration::from_millis(300)).unwrap();
    (bus, held, store)
}

#[test]
fn a_key_is_kept_replaced_and_removed_and_no_other_is_touched() {
    let other = HashMap::from([("application".to_owned(), "mail".to_owned())]);
    let held = Held {
        items: vec![(format!("{KEYRING}/1"), other, b"theirs".to_vec())],
        ..Held::default()
    };
    let (_bus, held, mut store) = store("keys-kept", held);
    let one = "api.example.com";
    assert_eq!(store.key(one), Ok(None));
    assert_eq!(store.remove(one), Ok(false));
    store.store(one, "sk-made-up-1").unwrap();
    store.store("api.example.org", "sk-made-up-3").unwrap();
    store.store(one, "sk-made-up-2").unwrap();
    assert_eq!(store.key(one), Ok(Some("sk-made-up-2".to_owned())));
    assert_eq!(store.remove(one), Ok(true));
    assert_eq!(store.key(one), Ok(None));
    let left = held.lock().unwrap();
    let left: Vec<&[u8]> = left.items.iter().map(|(.., secret)| &secret[..]).collect();
    assert_eq!(left, [&b"theirs"[..], b"sk-made-up-3"]);
}

#[test]
fn a_locked_store_is_opened_by_the_person_or_nothing_is_read() {
    let locked = |opens: bool| {
        let own = [("application", "offhand"), ("place", "a.b")];
        let own = own.map(|(name, value)| (name.to_owned(), value.to_owned()));
        Held {
            items: vec![(format!("{KEYRING}/1"), own.into(), b"sk-1".to_vec())],
            locked: true,
            opens,
            ..Held::default()
        }
    };
    let (bus, _, mut store_) = store("keys-opened", locked(true));
    assert_eq!(store_.key("a.b"), Ok(Some("sk-1".to_owned())));
    let asked = |bus: &Fake| {
        bus.calls()
            .iter()
            .filter(|call| call.contains("Prompt"))
            .count()
    };
    assert_eq!(asked(&bus), 1);
    let (bus, held, mut store_) = store("keys-closed", locked(false));
    for error in [
        store_.key("a.b").unwrap_err(),
        store_.store("a.b", "sk-2").unwrap_err(),
        store_.remove("a.b").unwrap_err(),
    ] {
        assert!(error.message.contains("was not opened"), "{error}");
    }
    assert_eq!(asked(&bus), 3);
    assert_eq!(held.lock().unwrap().items[0].2, b"sk-1");
}

#[test]
fn a_session_with_no_store_or_no_keyring_says_so() {
    let gone = "org.freedesktop.DBus.Error.ServiceUnknown";
    let bus = Fake::start("keys-none", move |call| refuse(call, gone));
    let opened = Bus::open(&bus.door(), LIMIT * 10).unwrap();
    let error = KeyStore::on(opened, LIMIT).err().unwrap();
    assert_eq!(error.code, ErrorCode::Unsupported);
    assert!(error.message.contains("has no key store"), "{error}");
    let empty = Held {
        empty: true,
        ..Held::default()
    };
    let (_bus, _, mut store) = store("keys-empty", empty);
    let error = store.store("a.b", "sk-1").unwrap_err();
    assert!(error.message.contains("no default keyring"), "{error}");
}
