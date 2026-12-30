//! One connection to a D-Bus bus, over a Unix socket of this computer that
//! `local` opened. `zbus` gives the words of the protocol and nothing else:
//! its build here (the feature `core`) writes and reads the lines of the
//! handshake and the messages, and has no connection, no thread and no way
//! to open a socket of its own.
//!
//! Calls go out several at once and their answers are read as they come,
//! so a tree costs a few trips and not one for each fact. The answers to
//! what went out at once all come within the limit the connection was
//! opened with, `limits.request_millis`, counted from the moment the calls
//! were sent and whatever else arrives meanwhile: a bus, or an app behind
//! it, that stops answering, answers a byte at a time or sends what nobody
//! asked for without end, ends the call with `io` at that moment. So does
//! a message longer than `MESSAGE_MOST`, before it is read. A connection
//! that failed is not used again.
//!
//! A bus hands a connection whatever any other connection sends it, so a
//! message is the answer to a call only when it names that call and comes
//! from the connection that was called (`Bus::answers`).

use std::collections::HashMap;
use std::fmt::Display;
use std::num::NonZeroU32;
use std::time::Duration;

use offhand_core::error::{Error, ErrorCode};
use serde::Serialize;
use serde::de::DeserializeOwned;
use zbus::connection::handshake::{AuthMechanism, Command};
use zbus::message::{Builder, Message, PrimaryHeader, Type};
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
const LINE: usize = 16 * 1024;

/// The longest message that is read, in bytes. D-Bus allows one of 128
/// MiB, and the header says the length before the rest comes, so a bus or
/// an app could have offhand set that much aside with 16 bytes. The
/// longest answer a tree needs lists the children of one element, at most
/// 60 bytes a child as GTK 3 names them (the app's name, such as `:1.42`,
/// and a path such as `/org/a11y/atspi/accessible/12345`, each with its
/// length, padded): 0.7 MiB for the 12,036 elements of the largest window
/// read so far if one element held them all, and 3 MiB for the 50,000 a
/// read stops at. This is five times that; a field that holds more text
/// than this ends the read of its window.
const MESSAGE_MOST: usize = 16 * 1024 * 1024;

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
    /// The connection that holds each name that was called, by its own
    /// name, as the bus said when the name was first called.
    holders: HashMap<String, String>,
    /// What is in the frame that was found over this connection is read
    /// with no place: its app gives none on the screen, or one that is not
    /// true (`frame`).
    pub(crate) placeless: bool,
}

impl Bus {
    /// Connects to the bus at `door` as the user offhand runs as. What the
    /// bus says to each thing it is sent, now and in every later call,
    /// comes within `limit` or not at all, and so does all of this once the
    /// connection is there.
    pub(crate) fn open(door: &Door, limit: Duration) -> Result<Self, Error> {
        let mut wire = Wire::open(door, limit).map_err(lost)?;
        let _within = wire.over.within(limit);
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
            holders: HashMap::new(),
            placeless: false,
        };
        // The first call a bus takes: it gives the connection its name.
        match bus.daemon("Hello", &())? {
            Ok(_) => Ok(bus),
            Err(refusal) => Err(lost(refusal.words)),
        }
    }

    /// Gives all that is asked from here on `all` together: an app of many
    /// elements is asked many times, and each answer has a limit of its own.
    pub(crate) fn lasts(&self, all: Duration) {
        self.wire.over.lasts(all);
    }

    /// The bus's own answer to its method `member`.
    fn daemon<B: Serialize + DynamicType>(
        &mut self,
        member: &str,
        body: &B,
    ) -> Result<Answer, Error> {
        let call = self.method(DAEMON, "/org/freedesktop/DBus", DAEMON, member, body)?;
        let answer = self.answers(&[call])?.pop();
        answer.ok_or_else(|| lost("it gave no answer"))
    }

    /// The connection that answers a call to `name`: `name` itself when it
    /// is the bus or a connection's own name, and else the connection that
    /// holds the name, which the bus is asked for once. When none holds it,
    /// the bus is asked to start the program that does, as it would for
    /// the call itself, and its refusal of that is the answer to the call.
    fn holder(&mut self, name: &str) -> Result<Result<String, Refusal>, Error> {
        if name == DAEMON || name.starts_with(':') {
            return Ok(Ok(name.to_owned()));
        }
        if let Some(holder) = self.holders.get(name) {
            return Ok(Ok(holder.clone()));
        }
        let mut holder = self.daemon("GetNameOwner", &name)?;
        if holder.is_err() {
            // 0: no flags, the only value there is.
            if let Err(refusal) = self.daemon("StartServiceByName", &(name, 0_u32))? {
                return Ok(Err(refusal));
            }
            holder = self.daemon("GetNameOwner", &name)?;
        }
        if let Err(refusal) = holder {
            return Ok(Err(refusal));
        }
        let holder: Option<String> = read(&holder);
        let holder = holder.ok_or_else(|| lost(format!("it did not say who holds {name}")))?;
        self.holders.insert(name.to_owned(), holder.clone());
        Ok(Ok(holder))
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

    /// Sends `calls` and returns the answer to each, in their order. The
    /// answer to a call is the first message that names the call by its
    /// number and comes from the connection that was called, or, when it
    /// is a refusal, from the bus, which answers for a connection that is
    /// gone. Every other message is dropped: a signal, an answer to a call
    /// nobody waits for, a second answer, and what another connection sent
    /// under the number of a call.
    pub(crate) fn answers(&mut self, calls: &[Message]) -> Result<Vec<Answer>, Error> {
        let mut answers = Vec::with_capacity(calls.len());
        for calls in calls.chunks(AT_ONCE) {
            let mut from = Vec::with_capacity(calls.len());
            for call in calls {
                let header = call.header();
                let to = header.destination().map(ToString::to_string);
                from.push(self.holder(&to.unwrap_or_default())?);
            }
            // A call to a name no connection holds is not sent: the bus
            // refused it already.
            let refused = |from: &Result<String, Refusal>| from.clone().err().map(Err);
            let mut got: Vec<Option<Answer>> = from.iter().map(refused).collect();
            let sent = calls.iter().zip(&got).filter(|(_, got)| got.is_none());
            let bytes = sent.flat_map(|(call, _)| call.data().bytes());
            let bytes: Vec<u8> = bytes.copied().collect();
            self.wire.send(&bytes).map_err(lost)?;
            let mut missing = got.iter().filter(|got| got.is_none()).count();
            while missing > 0 {
                let reply = self.next()?;
                let (serial, sender) = {
                    let header = reply.header();
                    let sender = header.sender().map(ToString::to_string);
                    (header.reply_serial(), sender)
                };
                let asked = |call: &Message| Some(call.primary_header().serial_num()) == serial;
                let Some(place) = calls.iter().position(asked) else {
                    continue;
                };
                let (Ok(holder), None) = (&from[place], &got[place]) else {
                    continue;
                };
                let called = sender.as_ref() == Some(holder);
                let bus = sender.as_deref() == Some(DAEMON);
                got[place] = Some(match reply.message_type() {
                    Type::MethodReturn if called => Ok(reply),
                    Type::Error if called || bus => Err(refusal(&reply)),
                    Type::MethodReturn | Type::Error | Type::MethodCall | Type::Signal => continue,
                });
                missing -= 1;
            }
            answers.extend(got.into_iter().flatten());
        }
        Ok(answers)
    }

    /// Takes the name `name`, for calls to it to come to this connection.
    pub(crate) fn takes_name(&mut self, name: &str) -> Result<(), Error> {
        // 4: no wait in a queue behind another that has it. 1: it is ours.
        let answer = self.daemon("RequestName", &(name, 4_u32))?;
        match read::<u32>(&answer) {
            Some(1) => Ok(()),
            _ => Err(lost(format!("it did not give out the name {name}"))),
        }
    }

    /// The next message that comes unasked, or None after `idle`.
    pub(crate) fn comes(&mut self, idle: Duration) -> Result<Option<Message>, Error> {
        if !self.wire.waits(idle).map_err(lost)? {
            return Ok(None);
        }
        self.next().map(Some)
    }

    /// Answers `call` with `body`.
    pub(crate) fn returns<B: Serialize + DynamicType>(
        &mut self,
        call: &Message,
        body: &B,
    ) -> Result<(), Error> {
        let header = call.header();
        self.says(Message::method_return(&header), body)
    }

    /// Says to `call` that there is no such method, or not with those values.
    pub(crate) fn refuses(&mut self, call: &Message) -> Result<(), Error> {
        let name = "org.freedesktop.DBus.Error.UnknownMethod";
        let header = call.header();
        let answer = Message::error(&header, name);
        self.says(answer, &"offhand does not take this call")
    }

    /// Sends a signal to whoever listens.
    pub(crate) fn signals<B: Serialize + DynamicType>(
        &mut self,
        path: &str,
        interface: &str,
        member: &str,
        body: &B,
    ) -> Result<(), Error> {
        let signal = Message::signal(path, interface, member);
        self.says(signal, body)
    }

    fn says<B: Serialize + DynamicType>(
        &mut self,
        what: Builder<'_>,
        body: &B,
    ) -> Result<(), Error> {
        let serial = self.serial;
        self.serial = serial.checked_add(1).unwrap_or(NonZeroU32::MIN);
        let message = what.serial(serial).build(body).map_err(lost)?;
        self.wire.send(message.data().bytes()).map_err(lost)
    }

    /// The next message the bus sends.
    fn next(&mut self) -> Result<Message, Error> {
        let mut bytes = vec![0; HEAD];
        self.wire.fill(&mut bytes).map_err(lost)?;
        // `zbus` refuses a length over what D-Bus allows.
        let (_, length) = PrimaryHeader::parse_with_len(&bytes).map_err(lost)?;
        if length > MESSAGE_MOST {
            return Err(lost(format!(
                "it sent a message of {length} bytes, and offhand reads none longer than \
                 {MESSAGE_MOST}"
            )));
        }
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
