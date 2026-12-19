//! `window` lines: what a session does to its own window as a whole. A
//! line names no window, so it reaches no other.
//!
//! 1. Which mode runs which line, and where.
//!
//!    | line | dry run | background, person's desktop | background, agent's own desktop | drive |
//!    | --- | --- | --- | --- | --- |
//!    | `window front` | checked | `needs_drive` | `unsupported` | runs |
//!    | `window move`, `resize`, `minimize`, `maximize`, `restore` | checked | `needs_drive` | runs | runs |
//!
//!    Bringing a window to the front takes the person's front window and
//!    their keyboard focus, which is what drive mode is for. On the agent's
//!    own desktop nothing is in front and nothing holds the keyboard, so
//!    there is no front to bring a window to: the line is `unsupported`
//!    there, before anybody is asked. The other five take neither the
//!    pointer nor the keyboard, and on the agent's own desktop background
//!    mode runs them. On the person's desktop they change what the person
//!    sees, and background mode leaves the person's screen as it is, so
//!    there they are `needs_drive`.
//! 2. The front, honestly. Drive mode asks the platform for the front and
//!    reads back which window is in front. A system often refuses a
//!    program that is not in front itself. Then one key is pressed and let
//!    go (`FRONT_TAP`), through the guard that releases whatever is down
//!    and after a look at the stop key and at the person's own input, and
//!    the platform is asked once more. It is the only input drive mode
//!    posts while its window is not in front: a modifier key alone, with
//!    nothing between its press and its release, which is no command to
//!    the window that takes it. The pointer is not moved. A window that is
//!    still not in front is `refused`, and the answer says what the person
//!    can do. No answer says "in front" that was not read back.
//! 3. The safety gate allows all six. None sends, deletes, pays or
//!    closes; none changes what the window holds; each is undone by
//!    another of them. And none is a way round the drive rule that input
//!    goes only to the window in front: `front` reads the window before
//!    every event as before, so after `window minimize` the next line that
//!    posts input is refused.
//! 4. Reading back. A line is done only when the window reads as it asks;
//!    otherwise it is `refused` and says what the window is now, since an
//!    app may hold its window to a least or a fixed size, or take no
//!    change. `move` and `resize` are for a window that is neither
//!    minimized nor maximized: any other is `refused` with nothing asked,
//!    and names `window restore`. Neither is asked for a rectangle that
//!    would leave less than `SHOWN_LEAST` screen points of the window,
//!    across or down, on every display, or that is wider or taller than
//!    the displays together: such a line is `refused`, never cut to fit.
//! 5. The picture. A point is a pixel of the latest picture, and a window
//!    that one of the five was asked of is no longer the one in that
//!    picture: the session forgets the picture (`reshaping`), and a point
//!    is `stale_ref` until the next `observe` sends one. Elements are read
//!    again for every line, as always.

use super::Session;
use super::admit::Step;
use super::background::needs_drive;
use super::held::Held;
use super::own_desktop::no_window;
use super::pause::Pause;
use super::stop_key::StopKey;
use crate::actions::{Command, WindowChange};
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::Bounds;
use crate::platform::{
    Display, InputEvent, InputKey, Modifier, Placed, Platform, WindowHandle, WindowState,
};

/// The least width and height, in screen points, of the part of the
/// window that `window move` and `window resize` leave on one display.
// shortcut: a constant; make it a `[limits]` setting when someone wants a
// window parked further off a display, or held further onto one.
pub(super) const SHOWN_LEAST: u32 = 64;

/// The key drive mode presses and lets go before it asks for the front a
/// second time: a system gives the front to the program whose input came
/// last. A modifier alone is no command to the window that takes it.
// shortcut: one key, from what other tools do and not from a run here;
// change it when a run shows a system that wants another.
pub(super) const FRONT_TAP: InputKey = InputKey::Modifier(Modifier::Ctrl);

/// `unsupported` for `window front` in a session on the agent's own
/// desktop. `admit` asks this before the safety gate.
pub(super) fn offered(desktop: Desktop, command: &Command) -> Result<(), Error> {
    let front = Command::Window {
        change: WindowChange::Front,
    };
    match desktop {
        Desktop::Own if *command == front => Err(Error::new(
            ErrorCode::Unsupported,
            "on the agent's own desktop no window is in front and nothing holds the keyboard, so \
             `window front` has nothing to do there: a line reaches the session's window \
             wherever it lies",
        )),
        Desktop::Own | Desktop::Person => Ok(()),
    }
}

impl Session {
    /// Called when `step` is about to act: a `window` line that changes
    /// where the window is or how large makes the picture sent before it
    /// one of a window that was otherwise, so it is forgotten. `window
    /// front` changes neither.
    pub(super) fn reshaping(&mut self, step: &Step<'_>) {
        let runs = match (self.mode, self.desktop) {
            (Mode::Drive, _) | (Mode::Background, Desktop::Own) => true,
            (Mode::DryRun, _) | (Mode::Background, Desktop::Person) => false,
        };
        let reshapes = match step {
            Step::Window(WindowChange::Front) => false,
            Step::Window(
                WindowChange::Move { .. }
                | WindowChange::Resize { .. }
                | WindowChange::Minimize
                | WindowChange::Maximize
                | WindowChange::Restore,
            ) => true,
            Step::Click { .. }
            | Step::Move { .. }
            | Step::Drag { .. }
            | Step::Scroll { .. }
            | Step::Type { .. }
            | Step::Key { .. }
            | Step::Act { .. }
            | Step::Check { .. }
            | Step::Already
            | Step::Open(_)
            | Step::Wait(_)
            | Step::Approved => false,
        };
        if runs && reshapes {
            (self.picture, self.reshaped) = (None, true);
        }
    }
}

/// What a point is answered with once a `window` line has made the
/// session forget its picture.
pub(super) fn picture_is_old() -> Error {
    Error::new(
        ErrorCode::StaleRef,
        "a point is a pixel of the latest picture of the window, and a `window` line has run \
         since that picture was sent, so the window may be elsewhere or another size; call \
         observe with `screenshot: true` and name a pixel of that picture",
    )
}

/// A `window` line in background mode (see the module's table).
pub(super) fn background(
    platform: &mut dyn Platform,
    (window, desktop): (Option<WindowHandle>, Desktop),
    change: WindowChange,
) -> Result<(), Error> {
    let why = match (desktop, change) {
        (Desktop::Own, _) => {
            offered(desktop, &Command::Window { change })?;
            let now = request(platform, window.ok_or_else(no_window)?, change)?;
            return read_back(change, &now);
        }
        (Desktop::Person, WindowChange::Front) => {
            "`window front` takes the window in front and the keyboard"
        }
        (
            Desktop::Person,
            WindowChange::Move { .. }
            | WindowChange::Resize { .. }
            | WindowChange::Minimize
            | WindowChange::Maximize
            | WindowChange::Restore,
        ) => "a `window` line changes what the person sees on their desktop",
    };
    Err(needs_drive(desktop, why))
}

/// A `window` line in drive mode: as on the agent's own desktop, and
/// `window front` as the module says under 2.
pub(super) fn drive(
    platform: &mut dyn Platform,
    window: Option<WindowHandle>,
    change: WindowChange,
    stop_key: &mut StopKey,
    person: &mut Pause,
) -> Result<(), Error> {
    let window = window.ok_or_else(no_window)?;
    let now = request(platform, window, change)?;
    match change {
        WindowChange::Front if !now.front => {
            // The system refused. Nothing stays down: the guard lets go of
            // the key on every way out.
            let mut held = Held::new(platform);
            for event in [InputEvent::KeyDown(FRONT_TAP), InputEvent::KeyUp(FRONT_TAP)] {
                stop_key.check(held.platform())?;
                person.check(held.platform())?;
                held.post(&event)?;
            }
            drop(held);
            let now = platform.window(window, Some(change))?;
            read_back(change, &now)
        }
        WindowChange::Front
        | WindowChange::Move { .. }
        | WindowChange::Resize { .. }
        | WindowChange::Minimize
        | WindowChange::Maximize
        | WindowChange::Restore => read_back(change, &now),
    }
}

/// Looks at the window, refuses what is not to be asked, asks the
/// platform for `change`, and returns what the window read as afterwards.
fn request(
    platform: &mut dyn Platform,
    window: WindowHandle,
    change: WindowChange,
) -> Result<Placed, Error> {
    let was = platform.window(window, None)?;
    let folded = |blocks: bool, what: &str| {
        if !blocks {
            return Ok(());
        }
        Err(Error::new(
            ErrorCode::Refused,
            format!(
                "the session's window is {}, and a window is {what} only while it is not; run \
                 `window restore` first. Nothing was changed",
                state_word(was.state)
            ),
        ))
    };
    let normal = was.state == WindowState::Normal;
    match change {
        WindowChange::Front if was.front => return Ok(was),
        WindowChange::Front => folded(was.state == WindowState::Minimized, "brought to the front")?,
        WindowChange::Move { x, y } => {
            folded(!normal, "moved")?;
            on_a_display(platform, change, Bounds { x, y, ..was.bounds })?;
        }
        WindowChange::Resize { width, height } => {
            folded(!normal, "resized")?;
            let asked = Bounds {
                width,
                height,
                ..was.bounds
            };
            on_a_display(platform, change, asked)?;
        }
        WindowChange::Minimize | WindowChange::Maximize | WindowChange::Restore => {}
    }
    platform.window(window, Some(change))
}

/// `refused` unless `now`, read after the platform was asked for
/// `change`, is as the line asks.
fn read_back(change: WindowChange, now: &Placed) -> Result<(), Error> {
    if now.shows(change) {
        return Ok(());
    }
    let Bounds {
        x,
        y,
        width,
        height,
    } = now.bounds;
    let (state, front) = (state_word(now.state), in_front_word(now.front));
    let is = match now.state {
        WindowState::Minimized => format!("{state} and {front}"),
        WindowState::Normal | WindowState::Maximized => {
            format!("{state}, at {x},{y}, {width} by {height}, and {front}")
        }
    };
    let why = match change {
        WindowChange::Front => {
            "The system gives the front to a program in the background only at times, and did \
             not now, also after a key press of offhand's own. The person at the machine can \
             bring the window forward with a click on it; then send the lines that need it there"
        }
        WindowChange::Move { .. }
        | WindowChange::Resize { .. }
        | WindowChange::Minimize
        | WindowChange::Maximize
        | WindowChange::Restore => {
            "Its app or the system took none of the change, or a part of it, as an app does \
             that holds its window to a size; observe again"
        }
    };
    Err(Error::new(
        ErrorCode::Refused,
        format!(
            "`window {change}` was asked for and the window does not read so: it is {is}. {why}"
        ),
    ))
}

const fn state_word(state: WindowState) -> &'static str {
    match state {
        WindowState::Normal => "neither minimized nor maximized",
        WindowState::Minimized => "minimized",
        WindowState::Maximized => "maximized",
    }
}

const fn in_front_word(front: bool) -> &'static str {
    if front { "in front" } else { "not in front" }
}

/// `refused` when the rectangle `asked` for the window would show too
/// little of it on every display, or is larger than the displays together.
fn on_a_display(
    platform: &mut dyn Platform,
    change: WindowChange,
    asked: Bounds,
) -> Result<(), Error> {
    let displays = platform.displays()?;
    let refused = |why: String| {
        Err(Error::new(
            ErrorCode::Refused,
            format!("`window {change}` {why}. Nothing was changed"),
        ))
    };
    if displays.is_empty() {
        return refused("cannot be held to a display: the desktop lists none".to_owned());
    }
    // How much of `asked` lies inside `display`, across and down.
    let shared = |display: &Display| {
        let side = |from: i32, size: u32, of: i32, of_size: u32| {
            let (from, of) = (i64::from(from), i64::from(of));
            (from + i64::from(size)).min(of + i64::from(of_size)) - from.max(of)
        };
        let on = display.bounds;
        (
            side(asked.x, asked.width, on.x, on.width),
            side(asked.y, asked.height, on.y, on.height),
        )
    };
    let edges = |start: fn(&Bounds) -> (i32, u32)| {
        let sides = displays.iter().map(|display| start(&display.bounds));
        let ends = sides
            .clone()
            .map(|(at, size)| i64::from(at) + i64::from(size));
        let from = sides.map(|(at, _)| i64::from(at)).min().unwrap_or(0);
        ends.max().unwrap_or(0) - from
    };
    let (wide, high) = (
        edges(|bounds| (bounds.x, bounds.width)),
        edges(|bounds| (bounds.y, bounds.height)),
    );
    if i64::from(asked.width) > wide || i64::from(asked.height) > high {
        return refused(format!(
            "asks for a window of {} by {}, larger than the displays together, which are {wide} \
             by {high}",
            asked.width, asked.height
        ));
    }
    let least = i64::from(SHOWN_LEAST);
    let shows = |display: &Display| {
        let (across, down) = shared(display);
        across >= least && down >= least
    };
    if displays.iter().any(shows) {
        return Ok(());
    }
    refused(format!(
        "would leave the window at {},{}, {} by {}, with less than {SHOWN_LEAST} by {SHOWN_LEAST} \
         screen points of it on any display, where nobody could see it or bring it back",
        asked.x, asked.y, asked.width, asked.height
    ))
}
