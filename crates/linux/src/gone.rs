//! What a read of an element or of a tree does about an app that left the
//! bus, or an element it no longer knows.

use offhand_core::error::{Error, ErrorCode};
use zbus::message::Message;

use crate::bus::{Answer, Bus};

/// The errors a bus answers a call with in place of a connection that is
/// no longer on it: one that left before the call came, by the name
/// `dbus-daemon` and the name `dbus-broker` give that, and one that left
/// without answering.
pub(crate) const APP_GONE: [&str; 3] = [
    "org.freedesktop.DBus.Error.ServiceUnknown",
    "org.freedesktop.DBus.Error.NameHasNoOwner",
    "org.freedesktop.DBus.Error.NoReply",
];

/// The `stale_ref` for an element that is not there.
pub(crate) fn vanished() -> Error {
    Error::new(
        ErrorCode::StaleRef,
        "the element is gone from its app; observe the window again",
    )
}

/// Whether an answer is the bus's for a connection that is gone.
fn left(answer: &Answer) -> bool {
    let refused = answer.as_ref().err();
    refused.is_some_and(|refusal| APP_GONE.contains(&refusal.name.as_str()))
}

/// The answers to `calls`, each to the one element a read asks about: its
/// app leaving the bus is the element gone.
pub(crate) fn alone(bus: &mut Bus, calls: &[Message]) -> Result<Vec<Answer>, Error> {
    let answers = bus.answers(calls)?;
    if answers.iter().any(left) {
        return Err(vanished());
    }
    Ok(answers)
}

/// The answers to `calls`, each to an element of the tree. An app that
/// left the bus is an `io` error, whichever element was its.
pub(crate) fn answered(bus: &mut Bus, calls: &[Message]) -> Result<Vec<Answer>, Error> {
    let answers = bus.answers(calls)?;
    if answers.iter().any(left) {
        return Err(Error::new(
            ErrorCode::Io,
            "the window's app went away while the window was read, so what was read of it is \
             not the whole window",
        ));
    }
    Ok(answers)
}
