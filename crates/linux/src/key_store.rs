//! The keys offhand keeps for the person in the key store of their session:
//! the Secret Service (`org.freedesktop.secrets`), which GNOME Keyring,
//! KWallet and KeePassXC give, over the session bus.
//!
//! An item of offhand's own is told by two attributes: that it is offhand's,
//! and the place its key goes to. Nothing else in the store is looked for,
//! read or changed. The key goes over the bus as it is (`plain`): the bus is a
//! Unix socket of the person's own, and whoever could listen there can ask the
//! store for the key itself.
//!
//! A store that is locked asks the person to open it, in a window of its own.
//! offhand does not hear of the answer: it looks whether the store opened,
//! for as long as a question to the person may wait.

use std::collections::HashMap;
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use serde::Serialize;
use serde::de::DeserializeOwned;
use zbus::wire::{DynamicType, ObjectPath, OwnedObjectPath};
use zbus::{Dict, OwnedVariant, Variant};

use crate::a11y_bus::{self, Named, NoBus};
use crate::bus::{Bus, PROPERTIES, lost, read};

const STORE: &str = "org.freedesktop.secrets";
const ROOT: &str = "/org/freedesktop/secrets";
const SERVICE: &str = "org.freedesktop.Secret.Service";
const COLLECTION: &str = "org.freedesktop.Secret.Collection";
const ITEM: &str = "org.freedesktop.Secret.Item";
const PROMPT: &str = "org.freedesktop.Secret.Prompt";

/// The path that stands for no object.
const NOTHING: &str = "/";

/// The error of a bus that has no program for a name.
const NO_SUCH_SERVICE: &str = "org.freedesktop.DBus.Error.ServiceUnknown";

/// The rest between two looks at a store the person is asked to open.
const LOOK: Duration = Duration::from_millis(200);

/// A secret as the store takes and gives it: the session it goes over, what
/// the cipher of that needs, the bytes, and what they are.
type Secret = (OwnedObjectPath, Vec<u8>, Vec<u8>, String);

/// The key store of this session, for one task.
pub struct KeyStore {
    bus: Bus,
    /// The session with the store that secrets go over.
    session: OwnedObjectPath,
    /// How long the person has to open the store.
    wait: Duration,
}

impl KeyStore {
    /// Connects to it. `limit` is the longest one answer may take, and `wait`
    /// how long the person has to open a store that is locked.
    pub fn open(limit: Duration, wait: Duration) -> Result<Self, Error> {
        let session = a11y_bus::session(&Named::read(None), limit);
        let bus = session.map_err(|absent| match absent {
            NoBus::NoSession(why) => Error::new(
                ErrorCode::Unsupported,
                format!("no session bus leads to the key store: {why}"),
            ),
            NoBus::NotInstalled | NoBus::Failed(_) => absent.into(),
        })?;
        Self::on(bus, wait)
    }

    pub(crate) fn on(bus: Bus, wait: Duration) -> Result<Self, Error> {
        let mut store = Self {
            bus,
            session: OwnedObjectPath::try_from(NOTHING).map_err(lost)?,
            wait,
        };
        let plain = ("plain", Variant::from(""));
        let (_, session): (OwnedVariant, _) = store.ask(ROOT, SERVICE, "OpenSession", &plain)?;
        store.session = session;
        Ok(store)
    }

    /// The key for `place`, or none when none is stored.
    pub fn key(&mut self, place: &str) -> Result<Option<String>, Error> {
        let Some(item) = self.item(place)? else {
            return Ok(None);
        };
        let session = self.session.clone();
        let (secret,): (Secret,) = self.ask(&item, ITEM, "GetSecret", &session)?;
        // The error holds none of it.
        let key = String::from_utf8(secret.2);
        key.map(Some).map_err(|_| lost("the stored key is no text"))
    }

    /// Stores `key` for `place`, in the place of one that is there.
    pub fn store(&mut self, place: &str, key: &str) -> Result<(), Error> {
        let (collection,): (OwnedObjectPath,) = self.ask(ROOT, SERVICE, "ReadAlias", &"default")?;
        if collection.as_str() == NOTHING {
            return Err(Error::new(
                ErrorCode::Unsupported,
                "the key store of this session has no default keyring yet; make one in its own \
                 program first",
            ));
        }
        self.unlock(&collection, COLLECTION)?;
        let label = Variant::from(format!("offhand: the key for {place}"));
        let attributes: HashMap<String, String> = attributes(place)
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        let properties = HashMap::from([
            ("org.freedesktop.Secret.Item.Label", label),
            (
                "org.freedesktop.Secret.Item.Attributes",
                Variant::from(Dict::from(attributes)),
            ),
        ]);
        let secret = (
            &self.session,
            [0_u8; 0].as_slice(),
            key.as_bytes(),
            "text/plain",
        );
        let made = (properties, secret, true);
        let call = self
            .bus
            .method(STORE, &collection, COLLECTION, "CreateItem", &made)?;
        let (_, prompt): (OwnedObjectPath, OwnedObjectPath) = self.answer(call, "CreateItem")?;
        self.prompt(&prompt, |store| Ok(!store.found(place)?.is_empty()))
    }

    /// Removes the key for `place`. False when none was stored.
    pub fn remove(&mut self, place: &str) -> Result<bool, Error> {
        let Some(item) = self.item(place)? else {
            return Ok(false);
        };
        let (prompt,): (OwnedObjectPath,) = self.ask(&item, ITEM, "Delete", &())?;
        self.prompt(&prompt, |store| Ok(store.found(place)?.is_empty()))?;
        Ok(true)
    }

    /// The item that holds the key for `place`, opened.
    fn item(&mut self, place: &str) -> Result<Option<OwnedObjectPath>, Error> {
        let Some(item) = self.found(place)?.into_iter().next() else {
            return Ok(None);
        };
        self.unlock(&item, ITEM)?;
        Ok(Some(item))
    }

    /// Every item for `place`, those that can be read now first.
    fn found(&mut self, place: &str) -> Result<Vec<OwnedObjectPath>, Error> {
        let (mut open, locked): (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) =
            self.ask(ROOT, SERVICE, "SearchItems", &attributes(place))?;
        open.extend(locked);
        Ok(open)
    }

    /// Has the store open `object`, an item or a collection as `kind` says,
    /// for which it may ask the person.
    fn unlock(&mut self, object: &ObjectPath<'_>, kind: &str) -> Result<(), Error> {
        if !self.is_locked(object, kind)? {
            return Ok(());
        }
        let (_, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) =
            self.ask(ROOT, SERVICE, "Unlock", &[object])?;
        self.prompt(&prompt, |store| Ok(!store.is_locked(object, kind)?))
    }

    fn is_locked(&mut self, object: &ObjectPath<'_>, kind: &str) -> Result<bool, Error> {
        let (locked,): (OwnedVariant,) = self.ask(object, PROPERTIES, "Get", &(kind, "Locked"))?;
        bool::try_from(locked).map_err(lost)
    }

    /// Shows the person the question behind `prompt`, when there is one, and
    /// waits until `done`, or until their time to answer is up.
    fn prompt(
        &mut self,
        prompt: &ObjectPath<'_>,
        mut done: impl FnMut(&mut Self) -> Result<bool, Error>,
    ) -> Result<(), Error> {
        if prompt.as_str() != NOTHING {
            // It belongs to no window of offhand's.
            let () = self.ask(prompt, PROMPT, "Prompt", &"")?;
        }
        let until = Instant::now() + self.wait;
        while !done(self)? {
            if prompt.as_str() == NOTHING || Instant::now() >= until {
                return Err(Error::new(
                    ErrorCode::Io,
                    "the key store was not opened, so no key was read or changed; open it and \
                     try again",
                ));
            }
            sleep(LOOK);
        }
        Ok(())
    }

    /// What the store answers to `member` of `interface` on `object`.
    fn ask<B: Serialize + DynamicType, T: DeserializeOwned + zbus::Type>(
        &mut self,
        object: &str,
        interface: &str,
        member: &str,
        body: &B,
    ) -> Result<T, Error> {
        let call = self.bus.method(STORE, object, interface, member, body)?;
        self.answer(call, member)
    }

    fn answer<T: DeserializeOwned + zbus::Type>(
        &mut self,
        call: zbus::message::Message,
        member: &str,
    ) -> Result<T, Error> {
        let answer = self.bus.answers(&[call])?.pop();
        let answer = answer.ok_or_else(|| lost("it gave no answer"))?;
        match &answer {
            Err(refusal) if refusal.name == NO_SUCH_SERVICE => Err(Error::new(
                ErrorCode::Unsupported,
                "this session has no key store (nothing provides org.freedesktop.secrets); \
                 install GNOME Keyring or KWallet, or name the key in harness.key_env",
            )),
            Err(refusal) => Err(Error::new(
                ErrorCode::Io,
                format!("the key store refused {member}: {}", refusal.words),
            )),
            Ok(_) => read(&answer).ok_or_else(|| lost(format!("a strange answer to {member}"))),
        }
    }
}

/// What tells the item for `place` from every other.
fn attributes(place: &str) -> HashMap<&str, &str> {
    HashMap::from([("application", "offhand"), ("place", place)])
}
