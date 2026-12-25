//! An app for the live tests of the agent's own desktop, on a machine with
//! no app that has a window: this very test program, started a second time by
//! `open` for one of its tests, which is this app there and nothing anywhere
//! else. It shows one window and writes in its title what the window was
//! sent, and a second window, a dialog of it, on `d`.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process;
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::platform::Platform as _;
use x11rb::connection::Connection as _;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    AtomEnum, ConnectionExt as _, CreateWindowAux, EventMask, PropMode, Window as Id, WindowClass,
};
use x11rb::wrapper::ConnectionExt as _;

use super::{OwnDesktop, marked};
use crate::LinuxPlatform;
use crate::capture_tests::done;
use crate::open_tests::Scratch;
use crate::platform_tests::PATIENCE;
use crate::x11::Desktop;
use crate::xdg::Places;

/// The name of the test below, as a caller names it.
const TEST: &str = "own_desktop::live_app::the_app_of_the_other_tests";
/// What the app's window is called first, and the dialog.
pub(crate) const TITLE: &str = "ready";
pub(crate) const DIALOG: &str = "dialog";
pub(crate) const SIZE: (u16, u16) = (300, 200);
/// The variable that names a folder where the app writes what it was given.
const REPORT: &str = "OFFHAND_TEST_REPORT";

/// A desktop of its own that has this app and one that ends at once.
pub(crate) struct Desk {
    pub(crate) platform: LinuxPlatform,
    pub(crate) scratch: Scratch,
}

impl Desk {
    pub(crate) fn new(test: &str) -> Self {
        let mut scratch = Scratch::new(test);
        let program = env::current_exe().expect("this program's path");
        let app = |name: &str, more: &str| {
            let report = scratch.at("report");
            fs::create_dir_all(&report).expect("a folder for the report");
            let exec = format!("/usr/bin/env {REPORT}={report} {}", program.display());
            let test = format!("--ignored --exact {TEST}");
            scratch.entry(
                &format!("{name}.desktop"),
                &format!("Name={name}\nExec={exec} {test} {more}"),
            );
        };
        app("Plain App", "");
        scratch.entry("gone.desktop", "Name=Gone App\nExec=/bin/true");
        scratch.places.path = Places::from_env().path;
        let made = OwnDesktop::make(&scratch.places, (800, 600), PATIENCE);
        let (own, desktop) = made.unwrap_or_else(|error| panic!("a desktop: {error:?}"));
        let mut platform = LinuxPlatform::of(desktop, PATIENCE);
        platform.own = Some(own);
        Self { platform, scratch }
    }

    /// What the app wrote of its variable `name`.
    pub(crate) fn given(&self, name: &str) -> Option<String> {
        let file = PathBuf::from(self.scratch.at("report")).join(name);
        fs::read_to_string(file).ok()
    }

    /// The titles of the windows listed.
    pub(crate) fn titles(&mut self) -> Vec<String> {
        let windows = self.platform.windows().expect("a list of windows");
        windows.into_iter().map(|window| window.title).collect()
    }
}

/// How a title says that Ctrl was held.
const fn held(state: u16) -> &'static str {
    if state & 4 != 0 { "ctrl+" } else { "" }
}

struct App {
    own: Desktop,
    window: Id,
}

impl App {
    fn window(own: &Desktop, title: &str, (width, height): (u16, u16)) -> Id {
        let conn = own.conn();
        let id = conn.generate_id().expect("an id");
        let mask = EventMask::KEY_PRESS
            | EventMask::BUTTON_PRESS
            | EventMask::BUTTON_RELEASE
            | EventMask::BUTTON1_MOTION
            | EventMask::FOCUS_CHANGE;
        let look = CreateWindowAux::new()
            .background_pixel(0x0012_c456)
            .event_mask(mask);
        let class = WindowClass::INPUT_OUTPUT;
        done(conn.create_window(0, id, own.root, 0, 0, width, height, 0, class, 0, &look));
        let atom = |name: &[u8]| {
            let asked = conn.intern_atom(false, name).expect("a request").reply();
            asked.expect("an atom").atom
        };
        let (pid, cardinal) = (own.atoms._NET_WM_PID, AtomEnum::CARDINAL);
        let replace = PropMode::REPLACE;
        done(conn.change_property32(replace, id, pid, cardinal, &[process::id()]));
        let (takes, closes) = (atom(b"WM_PROTOCOLS"), atom(b"WM_DELETE_WINDOW"));
        done(conn.change_property32(replace, id, takes, AtomEnum::ATOM, &[closes]));
        Self::called(own, id, title);
        id
    }

    fn called(own: &Desktop, id: Id, title: &str) {
        let (name, kind) = (own.atoms._NET_WM_NAME, own.atoms.UTF8_STRING);
        let bytes = title.as_bytes();
        done(
            own.conn()
                .change_property8(PropMode::REPLACE, id, name, kind, bytes),
        );
    }

    /// The character the key `code` gives with nothing or Shift held, by the
    /// layout as it is now, since a key may have been lent one.
    fn typed(&self, code: u8, state: u16) -> Option<char> {
        let asked = self.own.conn().get_keyboard_mapping(code, 1);
        let gives = asked.expect("a request").reply().expect("a layout");
        let shift = usize::from(state & 1 != 0);
        let keysym = gives.keysyms.get(shift).copied().unwrap_or_default();
        match keysym {
            0xff0d => Some('\n'),
            0xff09 => Some('\t'),
            // A key that is held for another, as Shift is.
            0xffe1..=0xffee => None,
            code => char::from_u32(code & 0x00ff_ffff),
        }
    }

    // Only a few of the events of the protocol are sent to these windows.
    #[expect(clippy::wildcard_enum_match_arm)]
    fn runs(&self) {
        let mut said = String::new();
        loop {
            self.own.conn().sync().expect("the server");
            let event = self.own.conn().poll_for_event().expect("the server");
            let Some(event) = event else {
                sleep(Duration::from_millis(5));
                continue;
            };
            match event {
                Event::KeyPress(key) => {
                    let Some(typed) = self.typed(key.detail, key.state.into()) else {
                        continue;
                    };
                    if typed == 'd' && said.is_empty() {
                        let id = Self::window(&self.own, DIALOG, (100, 60));
                        let of = AtomEnum::WM_TRANSIENT_FOR;
                        let replace = PropMode::REPLACE;
                        let kind = AtomEnum::WINDOW;
                        let conn = self.own.conn();
                        done(conn.change_property32(replace, id, of, kind, &[self.window]));
                        done(conn.map_window(id));
                    }
                    said.push_str(&format!("{}{typed}", held(key.state.into())));
                }
                Event::ButtonPress(press) => {
                    let (x, y) = (press.event_x, press.event_y);
                    let held = held(press.state.into());
                    said.push_str(&format!("[{held}{} {x},{y}]", press.detail));
                }
                Event::ButtonRelease(up) => {
                    said.push_str(&format!("[up {},{}]", up.event_x, up.event_y));
                }
                Event::ClientMessage(_) => return,
                _ => continue,
            }
            Self::called(&self.own, self.window, &said);
        }
    }
}

/// The app, where `open` started this program for it.
#[test]
#[ignore = "is the app of the other tests here, and nothing by itself"]
fn the_app_of_the_other_tests() {
    let Ok(report) = env::var(REPORT) else {
        return;
    };
    for name in [
        "DISPLAY",
        "XDG_RUNTIME_DIR",
        "DBUS_SESSION_BUS_ADDRESS",
        marked::NAME,
    ] {
        let held = env::var(name).unwrap_or_default();
        fs::write(PathBuf::from(&report).join(name), held).expect("a report");
    }
    let own = Desktop::open(PATIENCE).expect("the display it was started on");
    let window = App::window(&own, TITLE, SIZE);
    done(own.conn().map_window(window));
    App { own, window }.runs();
}

/// Asks `ask` until it is so, for a few seconds.
pub(crate) fn soon(mut ask: impl FnMut() -> bool) -> bool {
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(5) {
        if ask() {
            return true;
        }
        sleep(Duration::from_millis(20));
    }
    false
}
