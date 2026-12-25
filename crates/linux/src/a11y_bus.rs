//! Where the accessibility bus is, and whether it answers. AT-SPI runs a
//! D-Bus bus of its own beside the session bus, and its address is looked
//! for where libatspi looks, in its order: the variable
//! `AT_SPI_BUS_ADDRESS`, the property `AT_SPI_BUS` of the X root window,
//! then `org.a11y.Bus` on the session bus, which starts the accessibility
//! bus when it is not running. Whatever the address and wherever it came
//! from, it is taken only when it names a Unix socket of this computer
//! (`bus_address`).

use std::env;
use std::path::PathBuf;
use std::time::Duration;

use offhand_core::error::{Error, ErrorCode};

use crate::atspi::{self, Fact};
use crate::bus::{Bus, PROPERTIES, lost, read};
use crate::bus_address;
use crate::local::Door;
use crate::window_list;
use crate::x11::Desktop;

/// The session bus's name for the program that starts the accessibility
/// bus, and its object there.
const LAUNCHER: (&str, &str) = ("org.a11y.Bus", "/org/a11y/bus");

/// The error of a bus that has no program for a name.
const NO_SUCH_SERVICE: &str = "org.freedesktop.DBus.Error.ServiceUnknown";

/// How much of the X property is read, in units of four bytes.
const PROPERTY_LONGS: u32 = 1024;

/// What names the accessibility bus or the session bus, as it was found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Named {
    /// `AT_SPI_BUS_ADDRESS`.
    pub(crate) variable: Option<String>,
    /// The property `AT_SPI_BUS` of the X root window.
    pub(crate) property: Option<String>,
    /// `DBUS_SESSION_BUS_ADDRESS`.
    pub(crate) session: Option<String>,
    /// `XDG_RUNTIME_DIR`, the folder a session bus listens in when no
    /// variable names it, or when an address says so (`unix:runtime=yes`).
    pub(crate) runtime: Option<String>,
}

impl Named {
    /// Reads the environment, and the root window of `desktop` when there
    /// is one. A variable that is empty, or is not text, names nothing.
    pub(crate) fn read(desktop: Option<&Desktop>) -> Self {
        let variable = |name| env::var(name).ok().filter(|value| !value.is_empty());
        let property = desktop.and_then(|desktop| {
            let atom = desktop.atoms.AT_SPI_BUS;
            let held = desktop.property(desktop.root, atom, PROPERTY_LONGS);
            window_list::text(&held.ok()??, false)
        });
        Self {
            variable: variable("AT_SPI_BUS_ADDRESS"),
            property,
            session: variable("DBUS_SESSION_BUS_ADDRESS"),
            runtime: variable("XDG_RUNTIME_DIR"),
        }
    }
}

/// Why there is no accessibility bus to ask.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NoBus {
    /// Nothing names the accessibility bus, and no session bus answers to
    /// say where it is. It holds the words of the failure.
    NoSession(String),
    /// The session bus has no program that starts the accessibility bus:
    /// at-spi2-core is not installed.
    NotInstalled,
    /// An address is not one of this computer (`unsupported`), or the bus
    /// it names does not answer (`io`).
    Failed(Error),
}

impl From<NoBus> for Error {
    fn from(absent: NoBus) -> Self {
        match absent {
            NoBus::NoSession(error) => Self::new(
                ErrorCode::Unsupported,
                format!(
                    "no session bus says where the accessibility bus is: {error}; run offhand \
                     inside the desktop session"
                ),
            ),
            NoBus::NotInstalled => Self::new(
                ErrorCode::Unsupported,
                "this session has no accessibility bus (nothing provides org.a11y.Bus); install \
                 at-spi2-core",
            ),
            NoBus::Failed(error) => error,
        }
    }
}

/// A connection to the session bus.
pub(crate) fn session(named: &Named, limit: Duration) -> Result<Bus, NoBus> {
    let door = match (&named.session, &named.runtime) {
        (Some(address), runtime) => {
            bus_address::door(address, runtime.as_deref()).map_err(NoBus::Failed)?
        }
        (None, Some(runtime)) => Door::File(PathBuf::from(runtime).join("bus")),
        (None, None) => {
            let unset = "neither DBUS_SESSION_BUS_ADDRESS nor XDG_RUNTIME_DIR is set";
            return Err(NoBus::NoSession(unset.to_owned()));
        }
    };
    Bus::open(&door, limit).map_err(|error| NoBus::NoSession(error.message))
}

/// A connection to the accessibility bus, and the one to the session bus
/// when that was asked where it is.
pub(crate) fn open(named: &Named, limit: Duration) -> Result<(Bus, Option<Bus>), NoBus> {
    let runtime = named.runtime.as_deref();
    if let Some(address) = named.variable.as_ref().or(named.property.as_ref()) {
        let door = bus_address::door(address, runtime).map_err(NoBus::Failed)?;
        let bus = Bus::open(&door, limit).map_err(NoBus::Failed)?;
        return Ok((bus, None));
    }
    let mut session = session(named, limit)?;
    let (launcher, object) = LAUNCHER;
    let asked = session.method(launcher, object, launcher, "GetAddress", &());
    let answers = asked.and_then(|asked| session.answers(&[asked]));
    let address = match answers.map_err(NoBus::Failed)?.pop() {
        Some(Err(refusal)) if refusal.name == NO_SUCH_SERVICE => return Err(NoBus::NotInstalled),
        Some(Err(refusal)) => return Err(NoBus::Failed(lost(refusal.words))),
        answer => answer.and_then(|answer| read::<String>(&answer)),
    };
    let address = address.ok_or_else(|| NoBus::Failed(lost("it named no accessibility bus")))?;
    let door = bus_address::door(&address, runtime).map_err(NoBus::Failed)?;
    let bus = Bus::open(&door, limit).map_err(NoBus::Failed)?;
    Ok((bus, Some(session)))
}

/// What `offhand doctor` reports of the accessibility bus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Accessibility {
    /// The bus answers and accessibility is switched on, or nothing says
    /// whether it is.
    Answers,
    /// The bus answers, and the session's switch for accessibility is off
    /// (`IsEnabled` of `org.a11y.Status`): apps of the toolkits that look
    /// at it keep their elements to themselves.
    Off,
    /// No session bus answers, with the words of the failure.
    NoSessionBus(String),
    /// at-spi2-core is not installed.
    NotInstalled,
    /// The bus was not reached or did not answer, with the words of the
    /// failure.
    Silent(String),
}

/// Whether the accessibility bus of this session answers. It asks the bus
/// which apps registered and reads no window. No wait is longer than
/// `limit` at a time.
pub fn accessibility(limit: Duration) -> Accessibility {
    let desktop = Desktop::open(limit).ok();
    probe(&Named::read(desktop.as_ref()), limit)
}

pub(crate) fn probe(named: &Named, limit: Duration) -> Accessibility {
    let (mut bus, asked) = match open(named, limit) {
        Ok(opened) => opened,
        Err(NoBus::NoSession(error)) => return Accessibility::NoSessionBus(error),
        Err(NoBus::NotInstalled) => return Accessibility::NotInstalled,
        Err(NoBus::Failed(error)) => return Accessibility::Silent(error.message),
    };
    let apps = atspi::ask(&mut bus, &atspi::registry(), Fact::Children);
    let apps = apps.and_then(|apps| bus.answers(&[apps]));
    match apps.map(|mut all| all.pop()) {
        Ok(Some(Ok(_))) => {}
        Ok(Some(Err(refusal))) => return Accessibility::Silent(refusal.words),
        Ok(None) => return Accessibility::Silent("the registry gave no answer".to_owned()),
        Err(error) => return Accessibility::Silent(error.message),
    }
    let session = asked.or_else(|| session(named, limit).ok());
    match session.and_then(switched_on) {
        Some(false) => Accessibility::Off,
        Some(true) | None => Accessibility::Answers,
    }
}

/// The session's switch for accessibility, or None when nothing says.
fn switched_on(mut session: Bus) -> Option<bool> {
    let (launcher, object) = LAUNCHER;
    let property = ("org.a11y.Status", "IsEnabled");
    let asked = session.method(launcher, object, PROPERTIES, "Get", &property);
    atspi::held(&session.answers(&[asked.ok()?]).ok()?.pop()?)
}
