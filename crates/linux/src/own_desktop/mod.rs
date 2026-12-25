//! The agent's own desktop on Linux: an X server of its own, with no screen,
//! that offhand finds installed and starts for the session (`server`). What
//! happens on it takes nothing from the person: it has a pointer, a
//! keyboard, a clipboard and a window in front of its own, and theirs is
//! another server's.
//!
//! What makes it a desktop beside the X server:
//! - A window manager, which offhand is itself (`manager`).
//! - A session bus of its own, by which the accessibility bus of this
//!   desktop is started. The elements of its windows come over that one, and
//!   an app that asks the session bus for its running copy does not find the
//!   person's there.
//! - A folder of its own in the place of `XDG_RUNTIME_DIR` (`room`).
//!
//! One thread keeps all of it. It starts the two servers, which the kernel
//! ends when that thread is gone, is the window manager after that, and ends
//! every program of the desktop when the platform is dropped (`marked`). An
//! offhand that is killed ends the two servers, and with the X server every
//! program that has a window.
//!
//! The question to the person and the watch on the stop key are on the
//! person's desktop, the one `DISPLAY` names, as on Windows. Without one the
//! desktop is made, and no line acts: a session that the person cannot stop
//! does not act.
//!
//! It is no sandbox. The apps run as the person, with their files.

use std::ffi::OsString;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use offhand_core::config::{Apps, Watch};
use offhand_core::error::{Error, ErrorCode};

use crate::a11y_bus::Named;
use crate::display_name;
use crate::local::Door;
use crate::open::Variable;
use crate::x11::Desktop;
use crate::xdg::Places;
use manager::Manager;
use notices::Notices;
use notices_window::Buttons;
pub(crate) use notices_window::WINDOW as NOTICES;
use opened::Opened;
pub(crate) use place::Placing;
use room::Room;
use server::{Programs, STARTS, Server};
use view::View;

#[cfg(test)]
mod accessible_tests;
mod arranging;
mod asked;
mod chooser;
#[cfg(test)]
mod chooser_tests;
#[cfg(test)]
mod live_app;
#[cfg(test)]
mod live_tests;
mod managed;
#[cfg(test)]
mod managed_tests;
mod manager;
pub(crate) mod marked;
mod notices;
#[cfg(test)]
mod notices_tests;
mod notices_window;
mod opened;
mod place;
#[cfg(test)]
mod place_tests;
mod platform;
mod post;
#[cfg(test)]
mod post_tests;
mod room;
#[cfg(test)]
mod room_tests;
mod server;
mod start;
mod view;
#[cfg(test)]
mod view_tests;

/// What names the person's desktop, or would have a program look there, and
/// so is taken from the environment of every program started here.
const THEIRS: [&str; 8] = [
    "AT_SPI_BUS_ADDRESS",
    "NO_AT_BRIDGE",
    "WAYLAND_DISPLAY",
    "WAYLAND_SOCKET",
    "WINDOWID",
    "DESKTOP_STARTUP_ID",
    "XDG_ACTIVATION_TOKEN",
    "DBUS_STARTER_ADDRESS",
];

/// What has a toolkit open its windows on X11, and give out its elements
/// without a switch that would be the person's setting.
const TOOLKITS: [(&str, &str); 8] = [
    ("XDG_SESSION_TYPE", "x11"),
    ("GDK_BACKEND", "x11"),
    ("QT_QPA_PLATFORM", "xcb"),
    ("SDL_VIDEODRIVER", "x11"),
    ("MOZ_ENABLE_WAYLAND", "0"),
    ("ELECTRON_OZONE_PLATFORM_HINT", "x11"),
    ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "1"),
    ("ACCESSIBILITY_ENABLED", "1"),
];

/// Whether the programs a desktop of the agent's own needs are installed, or
/// `unsupported` with the one that is not. It starts nothing.
pub fn installed() -> Result<(), Error> {
    server::find(&Places::from_env()).map(drop)
}

/// One desktop of offhand's own. Dropping it ends its programs, its servers
/// and its folder.
pub(crate) struct OwnDesktop {
    // The order of the fields is the order they end in.
    /// The watch window, once one shows this desktop.
    view: Option<View>,
    /// What its apps notify of, and what the buttons of the last reading do.
    notices: Notices,
    notice_buttons: Buttons,
    /// The newest that the caller was told of.
    notices_told: Option<u32>,
    _keeper: Keeper,
    /// The number of its display.
    number: u16,
    /// The programs and the apps installed, as the environment names them.
    places: Places,
    /// The variables the programs of this desktop are started with, but for
    /// the number of the start.
    variables: Vec<(&'static str, OsString)>,
    opened: Opened,
    room: Room,
}

/// The thread that keeps the desktop, which ends when this is dropped.
struct Keeper {
    stop: Option<Sender<()>>,
    keeps: Option<JoinHandle<()>>,
}

impl Drop for Keeper {
    fn drop(&mut self) {
        self.stop = None;
        if let Some(keeps) = self.keeps.take() {
            _ = keeps.join();
        }
    }
}

fn io(message: impl Into<String>) -> Error {
    Error::new(ErrorCode::Io, message)
}

/// The variables that put a program on the display `number`, in `room`.
fn variables(number: u16, room: &Room) -> Vec<(&'static str, OsString)> {
    let mut variables = vec![
        ("DISPLAY", OsString::from(format!(":{number}"))),
        ("XAUTHORITY", room.key_file().into()),
        ("XDG_RUNTIME_DIR", room.folder().into()),
        ("DBUS_SESSION_BUS_ADDRESS", room.bus_address().into()),
    ];
    let toolkits = TOOLKITS.into_iter();
    variables.extend(toolkits.map(|(name, value)| (name, OsString::from(value))));
    variables
}

/// A connection to the display `number`, whose server takes the key of
/// `room`.
fn joined(number: u16, room: &Room, limit: Duration) -> Result<Desktop, Error> {
    let named = display_name::Named { number, screen: 0 };
    let display = format!(":{number}");
    Desktop::connect_with(&named.door(), named, &display, limit, room.key()).map_err(Error::from)
}

/// What the thread that keeps a desktop is given.
struct Kept {
    programs: Programs,
    size: (u32, u32),
    limit: Duration,
    mark: String,
}

impl Kept {
    /// Starts the servers and takes the X server as its window manager. All
    /// of it ends with the calling thread.
    fn starts(&self, room: &Room) -> Result<(Server, Server, Manager, u16), Error> {
        let (server, number) = server::x_server(&self.programs.server, room, self.size)?;
        let manager = Manager::new(joined(number, room, self.limit)?, self.size)?;
        let mut variables = variables(number, room);
        variables.push((marked::NAME, format!("{}.0", self.mark).into()));
        let bus = server::bus(&self.programs.bus, room, &variables, &THEIRS)?;
        Ok((server, bus, manager, number))
    }
}

/// Keeps a desktop: says at `ready` that it is there, or why not, and ends
/// it once `stop` is closed. `room` comes back when it is made.
fn keeps(kept: &Kept, room: Room, ready: &Sender<Result<(Room, u16), Error>>, stop: &Receiver<()>) {
    let (mut server, bus, manager, number) = match kept.starts(&room) {
        Ok(started) => started,
        Err(error) => return drop(ready.send(Err(error))),
    };
    // Nobody waits any more: the desktop ends at once.
    if ready.send(Ok((room, number))).is_ok() {
        manager.runs(stop, &mut server);
    }
    marked::end(&kept.mark);
    drop(bus);
}

impl OwnDesktop {
    /// Makes a desktop of `size` pixels, with the programs in the folders of
    /// `places`, and connects to it. No wait for its X server is longer than
    /// `limit` once it runs.
    pub(crate) fn make(
        places: &Places,
        size: (u32, u32),
        limit: Duration,
    ) -> Result<(Self, Desktop), Error> {
        let programs = server::find(places)?;
        let room = Room::make().map_err(|error| {
            io(format!(
                "the folder of the agent's own desktop could not be made: {error}"
            ))
        })?;
        let kept = Kept {
            programs,
            size,
            limit,
            mark: room.mark.clone(),
        };
        let (ready, told) = mpsc::channel();
        let (stop, stopped) = mpsc::channel();
        let keeps = thread::Builder::new()
            .name("offhand own desktop".to_owned())
            .spawn(move || keeps(&kept, room, &ready, &stopped))
            .map_err(|error| io(format!("the agent's own desktop has no thread: {error}")))?;
        let keeper = Keeper {
            stop: Some(stop),
            keeps: Some(keeps),
        };
        // Each of the two servers has its time, and the requests theirs.
        let longest = STARTS * 2 + limit * 2;
        let (room, number) = told
            .recv_timeout(longest)
            .map_err(|_| io("the agent's own desktop was not ready in time"))??;
        let desktop = joined(number, &room, limit)?;
        let door = Door::File(room.folder().join("bus"));
        let own = Self {
            view: None,
            notices: Notices::serve(&door, limit)?,
            notice_buttons: Buttons::new(),
            notices_told: None,
            _keeper: keeper,
            number,
            places: places.clone(),
            variables: variables(number, &room),
            opened: Opened::default(),
            room,
        };
        Ok((own, desktop))
    }

    /// Sets which apps are not started here.
    pub(crate) fn keeps_out(&mut self, apps: &Apps) {
        self.places.apps.clone_from(apps);
    }

    /// The variables that a program is given to start on this desktop, as
    /// its start number `start`: each with its value, or none for one that
    /// is taken away.
    fn entering(&self, start: usize) -> Vec<Variable> {
        let taken = THEIRS.map(|name| (name, None));
        let mark = OsString::from(format!("{}.{start}", self.room.mark));
        let given = self.variables.iter().cloned();
        let given = given.chain([(marked::NAME, mark)]);
        let given = given.map(|(name, value)| (name, Some(value)));
        taken.into_iter().chain(given).collect()
    }

    /// Shows this desktop to the person as `watch` says, from now on.
    pub(crate) fn show(&mut self, watch: &Watch, limit: Duration) -> Result<(), Error> {
        // One at a time: the earlier one ends before the next is made.
        self.view = None;
        let own = joined(self.number, &self.room, limit)?;
        self.view = Some(View::start(own, watch, limit)?);
        Ok(())
    }

    /// Whether the person is shown this desktop now.
    pub(crate) fn shown(&self) -> bool {
        self.view.as_ref().is_some_and(View::shown)
    }

    /// Where the accessibility bus of this desktop is asked for.
    pub(crate) fn buses(&self, desktop: &Desktop) -> Named {
        Named {
            variable: None,
            session: Some(self.room.bus_address()),
            runtime: self.room.folder().to_str().map(str::to_owned),
            ..Named::read(Some(desktop))
        }
    }
}
