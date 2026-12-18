//! Which door the address of a D-Bus bus names. offhand reads the address
//! itself and takes only a Unix socket of this computer: an address can
//! name a TCP port too (`tcp:host=...`) or a program to run, and offhand
//! opens no network connection and runs nothing. No library is handed an
//! address to open.

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;

use offhand_core::error::{Error, ErrorCode};

use crate::local::Door;

/// The door `addresses` names: its first address, of those a `;` sets
/// apart, that is a Unix socket by its file (`unix:path=`) or by its
/// abstract name (`unix:abstract=`). Every other address is passed over,
/// and when none is left the bus is refused with `unsupported`.
pub(crate) fn door(addresses: &str) -> Result<Door, Error> {
    addresses.split(';').find_map(local).ok_or_else(|| {
        Error::new(
            ErrorCode::Unsupported,
            format!(
                "offhand uses local buses only, and the bus address `{addresses}` names no Unix \
                 socket of this computer; it opens no network connection"
            ),
        )
    })
}

/// The door one address names, or None when it names anything else. An
/// address is a transport, a colon, and `key=value` pairs with commas
/// between them.
fn local(address: &str) -> Option<Door> {
    let pairs = address.strip_prefix("unix:")?;
    let value = |key: &str| {
        let mut pairs = pairs.split(',').filter_map(|pair| pair.split_once('='));
        let (_, value) = pairs.find(|(name, _)| *name == key)?;
        unescaped(value)
    };
    if let Some(path) = value("path") {
        return Some(Door::File(PathBuf::from(OsString::from_vec(path))));
    }
    value("abstract").map(Door::Abstract)
}

/// `value` with each `%` and the two hex digits after it as the byte they
/// spell. None for an empty value and for a `%` that no two hex digits
/// follow.
fn unescaped(value: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut rest = value.bytes();
    while let Some(byte) = rest.next() {
        if byte == b'%' {
            let mut digit = || char::from(rest.next()?).to_digit(16);
            let spelled = digit()? * 16 + digit()?;
            bytes.push(u8::try_from(spelled).ok()?);
        } else {
            bytes.push(byte);
        }
    }
    (!bytes.is_empty()).then_some(bytes)
}
