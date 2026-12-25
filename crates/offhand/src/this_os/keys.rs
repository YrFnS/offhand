//! The key store of the system, and the question for a key.

#[cfg(target_os = "linux")]
use std::time::Duration;

use offhand_core::config::Config;
use offhand_core::error::Error;
#[cfg(not(any(windows, target_os = "linux")))]
use offhand_core::error::ErrorCode;
#[cfg(target_os = "linux")]
use offhand_linux::KeyStore;
#[cfg(windows)]
use offhand_windows::KeyStore;

/// The key store of the system. It asks the person to open one that is locked,
/// for as long as a question of offhand's waits.
fn key_store(config: &Config) -> Result<KeyStore, Error> {
    #[cfg(windows)]
    {
        let _ = config;
        Ok(KeyStore::default())
    }
    #[cfg(target_os = "linux")]
    {
        let millis = |millis: u32| Duration::from_millis(u64::from(millis));
        let wait = millis(config.safety.confirm_millis);
        KeyStore::open(millis(config.limits.request_millis), wait)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = config;
        let message = "offhand uses no key store on this system yet; name the key in \
                       harness.key_env";
        Err(Error::new(ErrorCode::Unsupported, message))
    }
}

/// What stands for a key store where there is none.
#[cfg(not(any(windows, target_os = "linux")))]
enum KeyStore {}

#[cfg(not(any(windows, target_os = "linux")))]
impl KeyStore {
    fn key(&mut self, _: &str) -> Result<Option<String>, Error> {
        match *self {}
    }

    fn store(&mut self, _: &str, _: &str) -> Result<(), Error> {
        match *self {}
    }

    fn remove(&mut self, _: &str) -> Result<bool, Error> {
        match *self {}
    }
}

/// The key that the key store of the system has for `place`, if any.
pub fn stored(config: &Config, place: &str) -> Result<Option<String>, Error> {
    key_store(config)?.key(place)
}

/// Puts `key` there for `place`, in the place of one that is there.
pub fn store(config: &Config, place: &str, key: &str) -> Result<(), Error> {
    key_store(config)?.store(place, key)
}

/// Removes the key for `place`. False when there was none.
pub fn remove(config: &Config, place: &str) -> Result<bool, Error> {
    key_store(config)?.remove(place)
}

/// Asks the person at the terminal, and shows nothing of what they type. None
/// when they cancel.
pub fn ask_hidden(question: &str) -> Result<Option<String>, Error> {
    #[cfg(windows)]
    {
        offhand_windows::ask_hidden(question)
    }
    #[cfg(target_os = "linux")]
    {
        offhand_linux::ask_hidden(question)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = question;
        let message = "offhand cannot hide what is typed on this system yet";
        Err(Error::new(ErrorCode::Unsupported, message))
    }
}
