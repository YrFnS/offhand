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
//!    there they are `needs_drive`. On the person's desktop drive mode
//!    runs `window maximize` only while the window is in front, else it
//!    is `refused` and names `window front`, and `window restore` before
//!    it for a minimized window: a system may bring a window it maximizes
//!    forward (Windows has no maximize that does not activate), and a
//!    window behind would then take the person's keyboard with no
//!    `window front` asked. A window that is maximized already is let
//!    be. On the agent's own desktop nothing is in front, and the line
//!    runs as the other four. For the same reason, where the platform
//!    says that a minimized window may come back in front
//!    (`Platform::restore_takes_front`: an X11 window manager, and every
//!    platform that has not said that its own does not), drive
//!    mode on the person's desktop refuses `window restore` of a
//!    minimized window before anything is asked and names `window front`,
//!    which is asked of a minimized window there and brings it back. A
//!    restore that only undoes a maximize runs everywhere.
//! 2. The front, honestly. Drive mode asks the platform for the front and
//!    reads back which window is in front. A system often refuses a
//!    program that is not in front itself. With the setting
//!    `drive.front_tap` off, as it is unless the person turns it on, the
//!    line is then `refused`, and the answer says that a click by the
//!    person brings the window forward. With it on, one key is pressed and
//!    let go (`FRONT_TAP`), through the guard that releases whatever is
//!    down and after a look at the stop key and at the person's own input
//!    before each of its two events, and the platform is asked once more.
//!    That key is the one exception to the rule that drive mode posts
//!    input only while its window is in front: it goes to whatever app the
//!    person has in front, which may act on a lone Ctrl, and no page of
//!    the system's makers says that it gets a program the front. The
//!    pointer is not moved. A window that is still not in front is
//!    `refused`. No answer says "in front" that was not read back.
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

mod display;

use display::on_a_display;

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
    InputEvent, InputKey, Modifier, Placed, Platform, WindowHandle, WindowState,
};

/// The key drive mode presses and lets go before it asks for the front a
/// second time, when `drive.front_tap` is on: a system gives the front
/// more readily to the program whose input came last. The app in front
/// takes it, and some act on a lone Ctrl (see `Drive::front_tap`).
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
    /// Called when `step` is about to act in `mode`: a `window` line that
    /// changes where the window is or how large makes the picture sent
    /// before it one of a window that was otherwise, so it is forgotten.
    /// `window front` changes neither.
    pub(super) fn reshaping(&mut self, mode: Mode, step: &Step<'_>) {
        let runs = match (mode, self.desktop) {
            (Mode::Auto | Mode::Drive, _) | (Mode::Background, Desktop::Own) => true,
            (Mode::DryRun | Mode::Guide, _) | (Mode::Background, Desktop::Person) => false,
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
            | Step::Hold(_)
            | Step::Release(_)
            | Step::Drag { .. }
            | Step::Scroll { .. }
            | Step::Type { .. }
            | Step::Key { .. }
            | Step::Act { .. }
            | Step::SetByHand { .. }
            | Step::Check { .. }
            | Step::Already
            | Step::Open(_)
            | Step::Close(_)
            | Step::Upload(_)
            | Step::Clipboard(_)
            | Step::Wait(_)
            | Step::Approved => false,
        };
        if runs && reshapes {
            (self.picture, self.reshaped) = (None, true);
        }
    }
}

/// What a point is answered with once a `window` line has made the
/// session forget its picture. The line may have been refused, after the
/// app took a part of the change or before anything was asked: either
/// way the picture is not trusted, and the answer does not say it ran.
pub(super) fn picture_is_old() -> Error {
    Error::new(
        ErrorCode::StaleRef,
        "a point is a pixel of the latest picture of the window, and a `window` line came \
         since that picture was sent, so the window may be elsewhere or another size, whether \
         that line ran or was refused; call observe with `screenshot: true` and name a pixel \
         of that picture",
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
            let now = request(platform, (window.ok_or_else(no_window)?, desktop), change)?;
            return read_back(change, &now, false);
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
    // Drive mode works on the person's desktop and no other.
    let now = request(platform, (window, Desktop::Person), change)?;
    match change {
        WindowChange::Front if !now.front && person.front_tap() => {
            // The system refused. Nothing stays down: the guard lets go of
            // the key on every way out.
            let mut held = Held::new(platform, person.down.clone());
            for event in [InputEvent::KeyDown(FRONT_TAP), InputEvent::KeyUp(FRONT_TAP)] {
                stop_key.check(held.platform())?;
                person.check(held.platform())?;
                person.posted = true;
                held.post(&event)?;
            }
            drop(held);
            let now = platform.window(window, Some(change))?;
            read_back(change, &now, true)
        }
        WindowChange::Front
        | WindowChange::Move { .. }
        | WindowChange::Resize { .. }
        | WindowChange::Minimize
        | WindowChange::Maximize
        | WindowChange::Restore => read_back(change, &now, false),
    }
}

/// Asks the platform for `change`, when it is one to ask on `desktop`, and
/// returns what the window read as afterwards.
fn request(
    platform: &mut dyn Platform,
    on: (WindowHandle, Desktop),
    change: WindowChange,
) -> Result<Placed, Error> {
    let was = askable(platform, on, change)?;
    if was.front && matches!(change, WindowChange::Front) {
        return Ok(was);
    }
    platform.window(on.0, Some(change))
}

/// Looks at the window and refuses what is not to be asked of it on
/// `desktop`. Changes nothing.
pub(super) fn askable(
    platform: &mut dyn Platform,
    (window, desktop): (WindowHandle, Desktop),
    change: WindowChange,
) -> Result<Placed, Error> {
    let was = platform.window(window, None)?;
    let person = matches!(desktop, Desktop::Person);
    let minimized = was.state == WindowState::Minimized;
    // Bringing this window back may take the person's front (see the
    // module under 1), so only `window front` does it.
    let fronts = person && minimized && platform.restore_takes_front();
    let back = if fronts { "front" } else { "restore" };
    let folded = |blocks: bool, what: &str| {
        if !blocks {
            return Ok(());
        }
        Err(Error::new(
            ErrorCode::Refused,
            format!(
                "the session's window is {}, and a window is {what} only while it is not; run \
                 `window {back}` first. Nothing was changed",
                state_word(was.state)
            ),
        ))
    };
    let normal = was.state == WindowState::Normal;
    match change {
        WindowChange::Front if was.front => {}
        WindowChange::Front => folded(minimized && !fronts, "brought to the front")?,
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
        WindowChange::Maximize => {
            if person && !was.front && was.state != WindowState::Maximized {
                return Err(maximize_behind(was.state, fronts));
            }
        }
        WindowChange::Restore if fronts => {
            return Err(Error::new(
                ErrorCode::Refused,
                "the session's window is minimized, and on this desktop a minimized window that \
                 is brought back may take the front and the keyboard, and only `window front` \
                 does that; run `window front`, which brings a minimized window back here. \
                 Nothing was changed",
            ));
        }
        WindowChange::Minimize | WindowChange::Restore => {}
    }
    Ok(was)
}

/// `refused` for `window maximize` on the person's desktop while the
/// session's window is not in front (see the module under 1). `fronts`
/// says that `window front` brings a minimized window back here.
fn maximize_behind(state: WindowState, fronts: bool) -> Error {
    let (is, first) = match state {
        WindowState::Minimized if fronts => ("minimized", "run `window front` first"),
        WindowState::Minimized => (
            "minimized",
            "run `window restore` and then `window front` first",
        ),
        WindowState::Normal | WindowState::Maximized => {
            ("not in front", "run `window front` first")
        }
    };
    Error::new(
        ErrorCode::Refused,
        format!(
            "the session's window is {is}, and on the person's desktop a window is maximized \
             only while it is in front: the system may bring a window it maximizes forward, \
             where it takes the keyboard, and only `window front` does that; {first}. Nothing \
             was changed"
        ),
    )
}

/// `refused` unless `now`, read after the platform was asked for
/// `change`, is as the line asks. `tapped` says that `window front`
/// pressed its key before the last request.
fn read_back(change: WindowChange, now: &Placed, tapped: bool) -> Result<(), Error> {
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
    let after = if tapped {
        ", also after a key press of offhand's own"
    } else {
        ""
    };
    let why = match change {
        WindowChange::Front => &format!(
            "The system gives the front to a program in the background only at times, and did \
             not now{after}. The person at the machine can bring the window forward with a \
             click on it; then send the lines that need it there"
        ),
        WindowChange::Move { .. }
        | WindowChange::Resize { .. }
        | WindowChange::Minimize
        | WindowChange::Maximize
        | WindowChange::Restore => {
            "Its app or the system took none of the change, or a part of it, as an app does \
             that holds its window to a size. The request cannot be taken back, and one that \
             hangs or is busy may still do it later; observe again"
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
