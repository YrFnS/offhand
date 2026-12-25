//! Where the key of an endpoint is read from: the environment variable
//! `harness.key_env` names, or a file of the person's that
//! `harness.key_file` names, which holds a key for each service of
//! `config::VENDORS`, or with `harness.key_store` the key store of the system,
//! which holds one for each host (see `keys`). Every reason for there being no key is in words that
//! hold nothing of a value.
//!
//! The file is one `service = key` a line; a line that starts with `#` and
//! an empty one are passed over. It is read only when nobody but the person
//! can read it, since a key in a file that others can read is not theirs
//! alone any more. The mode of a file says that on Linux and macOS. On
//! Windows offhand does not read who may open a file, so it takes no key
//! from one there.

use std::ffi::OsString;
use std::fs::File;
use std::io::Read as _;
use std::path::Path;

use offhand_core::config::Harness;
use offhand_core::error::Error;

/// The most bytes the file may hold: far more than a key for each service.
const FILE_BYTES_MOST: u64 = 64 * 1024;

/// Gives the key that the key store of the system has for a host, if any.
pub type Stored<'a> = &'a dyn Fn(&str) -> Result<Option<String>, Error>;

/// The key store of a test that is to read none.
#[cfg(test)]
pub fn no_store(place: &str) -> Result<Option<String>, Error> {
    panic!("the key store was asked for the key of {place}")
}

/// The key `settings` name, none when they name none, or why there is none.
pub(super) fn key(
    settings: &Harness,
    variable: &dyn Fn(&str) -> Option<OsString>,
    stored: Stored<'_>,
) -> Result<Option<String>, String> {
    if let (true, Some(place)) = (settings.key_store, settings.place()) {
        let key = stored(&place).map_err(|error| {
            format!(
                "the key for {place} (harness.key_store) was not read: {error}. Nothing was sent"
            )
        })?;
        let key = key.ok_or_else(|| {
            format!(
                "the key store has no key for {place} (harness.key_store); `offhand key set` puts \
                 one there. Nothing was sent"
            )
        })?;
        let key = sendable(&key).ok_or_else(|| {
            format!(
                "what the key store has for {place} (harness.key_store) is no key: it holds a \
                 character that is not visible ASCII. Nothing was sent"
            )
        });
        return key.map(Some);
    }
    let name = &settings.key_env;
    if !name.is_empty() {
        let Some(value) = variable(name) else {
            return Err(format!(
                "the environment has no variable `{name}` (harness.key_env), which is to hold \
                 the key of the endpoint, and nothing was sent"
            ));
        };
        let value = value.to_str().and_then(sendable).ok_or_else(|| {
            format!(
                "the variable `{name}` (harness.key_env) holds no key: it is empty, or holds a \
                 character that is not visible ASCII. Nothing was sent"
            )
        });
        return value.map(Some);
    }
    // The config takes a file only beside a service of the list.
    let Some((vendor, _)) = settings.vendor() else {
        return Ok(None);
    };
    in_file(&settings.key_file, vendor.word)
        .map(Some)
        .map_err(|why| {
            let file = settings.key_file.display();
            format!("the key file {file} (harness.key_file) {why}. Nothing was sent")
        })
}

/// `value` without the blank at either end, when it is what a header can
/// carry, so that no error of the client's speaks of it.
pub fn sendable(value: &str) -> Option<String> {
    let value = value.trim();
    let visible = !value.is_empty() && value.bytes().all(|c| c.is_ascii_graphic());
    visible.then(|| value.to_owned())
}

/// The key of the service `word` in the file at `path`, or why there is
/// none, in words that follow its name.
fn in_file(path: &Path, word: &str) -> Result<String, String> {
    let cannot = |error: std::io::Error| format!("cannot be read: {error}");
    // Before it is opened: a pipe would hold up whoever opens it.
    if !path.metadata().map_err(cannot)?.is_file() {
        return Err("is no file".to_owned());
    }
    let file = File::open(path).map_err(cannot)?;
    private(&file)?;
    let mut text = String::new();
    let read = file.take(FILE_BYTES_MOST).read_to_string(&mut text);
    // The error of a text that is no UTF-8 holds none of it.
    read.map_err(cannot)?;
    let lines = text.lines().map(str::trim);
    let mut lines = lines.filter(|line| !line.starts_with('#'));
    let value = lines
        .find_map(|line| {
            let (service, key) = line.split_once('=')?;
            (service.trim() == word).then_some(key)
        })
        .ok_or_else(|| format!("holds no line `{word} = <your key>`"))?;
    sendable(value).ok_or_else(|| {
        format!(
            "holds no key after `{word} =`: nothing is there, or a character that is not visible \
             ASCII"
        )
    })
}

/// Why `file` may be read by others than the person, if it may. Asked of the
/// open file, so that it is the one that is read.
#[cfg(unix)]
fn private(file: &File) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt as _;

    let held = file
        .metadata()
        .map_err(|error| format!("cannot be read: {error}"))?;
    let mode = held.permissions().mode() & 0o777;
    if mode & 0o077 == 0 {
        return Ok(());
    }
    Err(format!(
        "can be opened by others than you (its mode is {mode:03o}), so no key is taken from it. \
         Make it yours alone with `chmod 600`, and get a new key if others were here"
    ))
}

#[cfg(not(unix))]
fn private(_: &File) -> Result<(), String> {
    Err(
        "is not read on this system, where offhand does not look who else may open a file: put \
         the key in a variable and name it in harness.key_env"
            .to_owned(),
    )
}
