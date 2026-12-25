//! `offhand key`: puts the key of a model service into the key store of the
//! system, and removes it from there. `run` and `models` read it with
//! `harness.key_store` (see `run::key`).
//!
//! The person types the key at the terminal, which shows none of it. It is in
//! no argument, no file of offhand's, no output and no error. It is stored
//! for the host it goes to: a config file that names another host, as an
//! agent that can write the file could have it do, gets no key.

use offhand_core::config::{Harness, VENDORS};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::text::printable;
use serde_json::{Value, json};

use crate::args::{KeyArgs, KeyTask};
use crate::config_file;
use crate::run::sendable;
use crate::this_os::keys;

/// What the command asks of the system: `this_os::keys`, or a test's.
pub(crate) struct System<'a> {
    pub ask: &'a dyn Fn(&str) -> Result<Option<String>, Error>,
    pub stored: &'a dyn Fn(&str) -> Result<Option<String>, Error>,
    pub store: &'a dyn Fn(&str, &str) -> Result<(), Error>,
    pub remove: &'a dyn Fn(&str) -> Result<bool, Error>,
}

pub fn run(args: &KeyArgs) -> Result<(String, Value), Error> {
    let config = &config_file::load(args.config.as_deref())?;
    let system = System {
        ask: &keys::ask_hidden,
        stored: &|place| keys::stored(config, place),
        store: &|place, key| keys::store(config, place, key),
        remove: &|place| keys::remove(config, place),
    };
    run_on(args, &config.harness, &system)
}

pub(crate) fn run_on(
    args: &KeyArgs,
    harness: &Harness,
    system: &System<'_>,
) -> Result<(String, Value), Error> {
    let place = place(args.of.as_deref(), harness)?;
    match args.task {
        KeyTask::Set => {
            let question = format!("Key for {place} (it is not shown): ");
            let typed = (system.ask)(&question)?;
            let typed = typed.filter(|typed| !typed.trim().is_empty());
            let typed = typed.ok_or_else(|| refused("no key was typed, so none was stored"))?;
            let key = sendable(&typed).ok_or_else(|| {
                refused(
                    "what was typed holds a character that is not visible ASCII, which no key \
                     has, so it was not stored",
                )
            })?;
            (system.store)(&place, &key)?;
            if (system.stored)(&place)?.as_deref() != Some(&key) {
                return Err(Error::new(
                    ErrorCode::Io,
                    "the key store took the key and does not give it back",
                ));
            }
            let used = harness.key_store && harness.place().as_ref() == Some(&place);
            let next = if used {
                "offhand uses it from now on"
            } else {
                "offhand uses it once [harness] in the config file names that service and has \
                 `key_store = true`"
            };
            Ok((
                format!("the key for {place} is in the key store; {next}\n"),
                json!({ "place": place }),
            ))
        }
        KeyTask::Remove => {
            let removed = (system.remove)(&place)?;
            let said = if removed {
                format!("the key for {place} is removed\n")
            } else {
                format!("the key store has no key of offhand's for {place}\n")
            };
            Ok((said, json!({ "place": place, "removed": removed })))
        }
    }
}

fn refused(why: &str) -> Error {
    Error::new(ErrorCode::InvalidArgs, why)
}

/// The host that the key is for.
fn place(of: Option<&str>, harness: &Harness) -> Result<String, Error> {
    let Some(of) = of else {
        return harness.place().ok_or_else(|| {
            refused(
                "the config file names no endpoint, so say which service the key is for, as in \
                 `offhand key set openai`",
            )
        });
    };
    Harness::place_of(of).ok_or_else(|| {
        let words: Vec<&str> = VENDORS.iter().map(|vendor| vendor.word).collect();
        // A long one may be a key that was given in the place of a service.
        let shown = if of.chars().count() <= 20 {
            format!("`{}`", printable(of))
        } else {
            "that".to_owned()
        };
        refused(&format!(
            "{shown} is no service offhand knows ({}) and no host, such as api.example.com",
            words.join(", ")
        ))
    })
}
