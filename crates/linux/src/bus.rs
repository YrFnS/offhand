//! One connection to a D-Bus bus, over a Unix socket of this computer that
//! `local` opened. `zbus` gives the words of the protocol and nothing else:
//! its build here (the feature `core`) writes and reads the lines of the
//! handshake and the messages, and has no connection, no thread and no way
//! to open a socket of its own.
//!
//! Calls go out several at once and their answers are read as they come,
//! so a tree costs a few trips and not one for each fact. No wait for a
//! byte of an answer is longer than the limit the connection was opened
//! with, `limits.request_millis`: a bus, or an app behind it, that stops
//! answering ends the call with `io`. A connection that failed is not used
//! again.

use std::fmt::Display;
use std::num::NonZeroU32;
use std::time::Duration;

use offhand_core::error::{Error, ErrorCode};
use serde::Serialize;
use serde::de::DeserializeOwned;
use zbus::connection::handshake::{AuthMechanism, Command};
use zbus::message::{Message, PrimaryHeader, Type};
use zbus::wire::DynamicType;

use crate::local::{Door, Wire};

/// The bus itself, as every bus names it.
pub(crate) const DAEMON: &str = "org.freedesktop.DBus";

/// The interface every object answers a read of one property on.
pub(crate) const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

/// How many calls wait for their answer at once. A bus keeps count of the
/// answers a connection waits for, and one with no setting of its own for
/// that stops at 128.
const AT_ONCE: usize = 100;

/// The longest line of the handshake that is read.
const LINE: u64 = 16 * 1024;

/// How much of a message says how long the message is.
const HEAD: usize = 16;

/// The answer to a call that the bus or the app refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Refusal {
    /// The name of the error, such as
    /// `org.freedesktop.DBus.Error.ServiceUnknown`.
    pub(crate) name: String,
    /// What it says for a person.
    pub(crate) words: String,
}

pub(crate) type Answer = Result<Message, Refusal>;

/// What an answer holds, read as `T`. None for a refusal, and for an
/// answer that holds something else.
pub(crate) fn read<T: DeserializeOwned + zbus::Type>(answer: &Answer) -> Option<T> {
    answer.as_ref().ok()?.body().deserialize().ok()
}

/// The `io` error for a bus that cannot be talked to.
pub(crate) fn lost(error: impl Display) -> Error {
    Error::new(
        ErrorCode::Io,
        format!("the D-Bus bus stopped answering: {error}"),
    )
}

pub(crate) struct Bus {
    wire: Wire,
    /// The number the next call goes out under.
    serial: NonZeroU32,
}

impl Bus {
    /// Connects to the bus at `door` as the user offhand runs as. No wait
    /// for the bus, now or in a later call, is longer than `limit`.
    pub(crate) fn open(door: &Door, limit: Duration) -> Result<Self, Error> {
        let mut wire = Wire::open(door, limit).map_err(lost)?;
        // The byte that comes before the first line, then `AUTH EXTERNAL`
        // with no name and an empty answer to what the bus asks back: the
        // bus then goes by who holds the socket, which the kernel tells it.
        let auth = Command::Auth(Some(AuthMechanism::External), None);
        let nothing = Command::Data(None);
        let opening = format!("\0{auth}\r\n{nothing}\r\n");
        wire.send(opening.as_bytes()).map_err(lost)?;
        loop {
            let line = wire.line(LINE).map_err(lost)?;
            let said = line.parse::<Command>();
            if matches!(said, Ok(Command::Ok(_))) {
                break;
            }
            if !matches!(said, Ok(Command::Data(_))) {
                return Err(lost(format!("it did not take this user: {line}")));
            }
        }
        let begin = format!("{}\r\n", Command::Begin);
        wire.send(begin.as_bytes()).map_err(lost)?;
        let mut bus = Self {
            wire,
            serial: NonZeroU32::MIN,
        };
        // The first call a bus takes: it gives the connection its name.
        let hello = bus.method(DAEMON, "/org/freedesktop/DBus", DAEMON, "Hello", &())?;
        match bus.answers(&[hello])?.pop() {
            Some(Ok(_)) => Ok(bus),
            Some(Err(refusal)) => Err(lost(refusal.words)),
            None => Err(lost("it gave no answer")),
        }
    }

    /// A call of `member` of `interface` on the object at `path` of the
    /// connection `to`, to hand to `answers`. A name D-Bus does not allow,
    /// as one an app made up may be, is an `io` error.
    pub(crate) fn method<B: Serialize + DynamicType>(
        &mut self,
        to: &str,
        path: &str,
        interface: &str,
        member: &str,
        body: &B,
    ) -> Result<Message, Error> {
        let serial = self.serial;
        self.serial = serial.checked_add(1).unwrap_or(NonZeroU32::MIN);
        let call = Message::method_call(path, member)
            .destination(to)
            .interface(interface)
            .serial(serial);
        call.build(body).map_err(lost)
    }

    /// Sends `calls` and returns the answer to each, in their order.
    pub(crate) fn answers(&mut self, calls: &[Message]) -> Result<Vec<Answer>, Error> {
        let mut answers = Vec::with_capacity(calls.len());
        for calls in calls.chunks(AT_ONCE) {
            let bytes: Vec<u8> = calls
                .iter()
                .flat_map(|call| call.data().bytes())
                .copied()
                .collect();
            self.wire.send(&bytes).map_err(lost)?;
            let mut got: Vec<Option<Answer>> = calls.iter().map(|_| None).collect();
            let mut missing = calls.len();
            while missing > 0 {
                let reply = self.next()?;
                let serial = reply.header().reply_serial();
                let asked = |call: &Message| Some(call.primary_header().serial_num()) == serial;
                // A signal, or the answer to a call given up on, is no
                // answer to one of these.
                let Some(place) = calls.iter().position(asked) else {
                    continue;
                };
                let answer = match reply.message_type() {
                    Type::MethodReturn => Ok(reply),
                    Type::Error => Err(refusal(&reply)),
                    Type::MethodCall | Type::Signal => continue,
                };
                missing -= usize::from(got[place].replace(answer).is_none());
            }
            answers.extend(got.into_iter().flatten());
        }
        Ok(answers)
    }

    /// The next message the bus sends.
    fn next(&mut self) -> Result<Message, Error> {
        let mut bytes = vec![0; HEAD];
        self.wire.fill(&mut bytes).map_err(lost)?;
        // `zbus` refuses a length over what D-Bus allows, 128 MiB.
        let (_, length) = PrimaryHeader::parse_with_len(&bytes).map_err(lost)?;
        bytes.resize(length.max(HEAD), 0);
        self.wire.fill(&mut bytes[HEAD..]).map_err(lost)?;
        Message::from_parts(bytes, &mut Vec::new()).map_err(lost)
    }
}

/// What an error message says.
fn refusal(reply: &Message) -> Refusal {
    let header = reply.header();
    let name = header.error_name().map(ToString::to_string);
    Refusal {
        name: name.unwrap_or_default(),
        words: reply.body().deserialize().unwrap_or_default(),
    }
}
