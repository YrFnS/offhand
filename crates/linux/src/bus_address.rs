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
/// apart, that is a Unix socket by its file (`unix:path=`), by its
/// abstract name (`unix:abstract=`), or as the socket `bus` of the
/// session's folder (`unix:runtime=yes`), which is `runtime`, what
/// `XDG_RUNTIME_DIR` holds. Every other address is passed over, as is the
/// last kind where there is no such folder, and when none is left the bus
/// is refused with `unsupported`.
pub(crate) fn door(addresses: &str, runtime: Option<&str>) -> Result<Door, Error> {
    let mut each = addresses.split(';');
    let found = each.find_map(|address| local(address, runtime));
    found.ok_or_else(|| {
        let message = if addresses.split(';').any(in_runtime) {
            format!(
                "the bus address `{addresses}` names the socket `bus` in the folder \
                 XDG_RUNTIME_DIR names, and XDG_RUNTIME_DIR is not set"
            )
        } else {
            format!(
                "offhand uses local buses only, and the bus address `{addresses}` names no Unix \
                 socket of this computer; it opens no network connection"
            )
        };
        Error::new(ErrorCode::Unsupported, message)
    })
}

/// What `key` holds in `address`, when that is the address of a Unix
/// socket. An address is a transport, a colon, and `key=value` pairs with
/// commas between them.
fn value(address: &str, key: &str) -> Option<Vec<u8>> {
    let pairs = address.strip_prefix("unix:")?;
    let mut pairs = pairs.split(',').filter_map(|pair| pair.split_once('='));
    let (_, value) = pairs.find(|(name, _)| *name == key)?;
    unescaped(value)
}

/// True for an address that names the socket `bus` of the session's
/// folder.
fn in_runtime(address: &str) -> bool {
    value(address, "runtime").as_deref() == Some(b"yes".as_slice())
}

/// The door one address names, or None when it names anything else.
fn local(address: &str, runtime: Option<&str>) -> Option<Door> {
    if let Some(path) = value(address, "path") {
        return Some(Door::File(PathBuf::from(OsString::from_vec(path))));
    }
    if let Some(name) = value(address, "abstract") {
        return Some(Door::Abstract(name));
    }
    let folder = runtime.filter(|_| in_runtime(address))?;
    Some(Door::File(PathBuf::from(folder).join("bus")))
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
