//! Real input: the events drive mode posts, through the XTEST extension.
//!
//! An event enters the server's input stream as if the person's own mouse
//! or keyboard had made it, and goes to whatever is in front and under the
//! pointer. Core reads the window in front before it calls, and owns the
//! release of every key and button it presses.
//!
//! The server is asked after each event whether it took it, so an event
//! this returns `Ok` for was posted. A `Text` is not posted here: the
//! platform lays it out and types it (`typing`), with the wait after each
//! character and its presses announced.
//!
//! **A button stays down for a moment** (`drive.button_down_millis`, 30 ms
//! unless a settings file says otherwise). What a run showed, under openbox
//! on Ubuntu: for one press and one release posted with no time between
//! them, the text field of a Qt 5.15 app saw a press, a release, a double
//! click and a release, which selected the word under the pointer, and the
//! next text typed took that word's place. Posted 30 ms apart, the field
//! saw one press and one release (`toolkit_act_live_tests`).
//!
//! Why is read from three sources, and no run showed it. The X Input
//! protocol (`XI2proto.txt`, on events of attached slave devices) has the
//! server send a press to an app that listens to every device twice: from
//! the device that made it, and from the pointer that device moves. openbox
//! (`openbox/mouse.c`) takes each press in a window with a grab that stops
//! the pointer until it lets the press go on, which would hold back the
//! second of the two only. Qt 5.15.18 (`qxcbconnection_xi2.cpp`) drops the
//! second where it is the very next event of its kind, so a release that
//! got in between would make the late press a second one.

use std::thread;
use std::time::Duration;

use offhand_core::actions::{Button, Direction, Key, NamedKey};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{InputEvent, InputKey, Modifier};
use x11rb::connection::Connection;
use x11rb::errors::{ConnectionError, ReplyError};
use x11rb::protocol::xproto::{
    BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, ConnectionExt as _, KEY_PRESS_EVENT,
    KEY_RELEASE_EVENT, MOTION_NOTIFY_EVENT,
};
use x11rb::protocol::xtest::ConnectionExt as _;

use crate::person::{Person, Posts};
use crate::x11::{Desktop, lost};

/// How long nothing is posted after `event`: `down` after the press of a
/// button, the time a window manager has to let the press go on to the
/// app. A notch of the wheel is a press too and has no rest: a wheel in a
/// hand makes it as fast.
pub(crate) const fn rest(event: &InputEvent, down: Duration) -> Duration {
    match event {
        InputEvent::ButtonDown(_) => down,
        InputEvent::PointerMove { .. }
        | InputEvent::ButtonUp(_)
        | InputEvent::Wheel { .. }
        | InputEvent::KeyDown(_)
        | InputEvent::KeyUp(_)
        | InputEvent::Text(_) => Duration::ZERO,
    }
}

/// Posts `event` to the desktop, and rests after it (`rest`).
pub(crate) fn post(desktop: &Desktop, event: &InputEvent) -> Result<(), Error> {
    posted(desktop, event)?;
    thread::sleep(rest(event, desktop.button_down));
    Ok(())
}

fn posted(desktop: &Desktop, event: &InputEvent) -> Result<(), Error> {
    match event {
        InputEvent::PointerMove { x, y } => {
            let (x, y) = on_screen(*x, *y, screen(desktop)?)?;
            fake(desktop, MOTION_NOTIFY_EVENT, 0, x, y)
        }
        InputEvent::ButtonDown(button) => {
            let button = wired(desktop, logical(*button))?;
            fake(desktop, BUTTON_PRESS_EVENT, button, 0, 0)
        }
        InputEvent::ButtonUp(button) => {
            let button = wired(desktop, logical(*button))?;
            fake(desktop, BUTTON_RELEASE_EVENT, button, 0, 0)
        }
        // A wheel of no notches posts nothing, and asks nothing.
        InputEvent::Wheel { amount: 0, .. } => Ok(()),
        InputEvent::Wheel { direction, amount } => {
            // X has no wheel: a notch is a press and a release of one of
            // four buttons.
            let button = wired(desktop, notch(*direction))?;
            notches(
                *amount,
                || fake(desktop, BUTTON_PRESS_EVENT, button, 0, 0),
                || fake(desktop, BUTTON_RELEASE_EVENT, button, 0, 0),
            )
        }
        InputEvent::KeyDown(key) => fake(desktop, KEY_PRESS_EVENT, keycode(desktop, *key)?, 0, 0),
        InputEvent::KeyUp(key) => fake(desktop, KEY_RELEASE_EVENT, keycode(desktop, *key)?, 0, 0),
        InputEvent::Text(_) => Err(Error::new(
            ErrorCode::Unsupported,
            "typed text is laid out and typed by the platform; nothing was typed here",
        )),
    }
}

/// `amount` notches, each a `press` and a `release`. A notch's button is
/// held like any other, so its release is owed on a failure too.
pub(crate) fn notches(
    amount: u32,
    mut press: impl FnMut() -> Result<(), Error>,
    mut release: impl FnMut() -> Result<(), Error>,
) -> Result<(), Error> {
    (0..amount).try_for_each(|_| {
        press()?;
        // The button is down: its release is owed, so a failed one is
        // tried once more before the error is returned.
        release().or_else(|_| release())
    })
}

/// Posts through `post` with `posts` announced to the watch first, since
/// the server may report an event before `post` returns, and taken back
/// where the post fails: an announcement left standing would take the
/// person's next press for offhand's own.
pub(crate) fn announced(
    person: Option<&Person>,
    posts: Option<Posts>,
    post: impl FnOnce() -> Result<(), Error>,
) -> Result<(), Error> {
    let told = person.zip(posts);
    let told = told.map(|(person, posts)| (person, person.posting(posts)));
    let posted = post();
    if let (Err(_), Some((person, posts))) = (&posted, told) {
        person.retract(posts);
    }
    posted
}

/// Posts one event and waits for the server to say it took it. `detail`
/// is the key or the button, and (`x`, `y`) where a move goes.
pub(crate) fn fake(desktop: &Desktop, kind: u8, detail: u8, x: i16, y: i16) -> Result<(), Error> {
    // Time 0: now. Device 0: the core pointer and keyboard.
    let sent = desktop
        .conn()
        .xtest_fake_input(kind, detail, 0, desktop.root, x, y, 0)
        .map_err(unsent)?;
    sent.check().map_err(|error| match error {
        ReplyError::X11Error(error) => Error::new(
            ErrorCode::Io,
            format!("the X server did not take an input event: {error:?}"),
        ),
        ReplyError::ConnectionError(error) => lost(error),
    })
}

/// The error for an event that was never sent.
fn unsent(error: ConnectionError) -> Error {
    if matches!(error, ConnectionError::UnsupportedExtension) {
        return Error::new(
            ErrorCode::Unsupported,
            "this X server has no XTEST extension, so offhand cannot post input to it",
        );
    }
    lost(error)
}

/// The width and height of the screen right now, in pixels: a change of
/// the displays changes it.
fn screen(desktop: &Desktop) -> Result<(u16, u16), Error> {
    let asked = desktop.conn().get_geometry(desktop.root).map_err(lost)?;
    let size = asked.reply().map_err(lost)?;
    Ok((size.width, size.height))
}

/// The point (`x`, `y`) as the server takes it. A point outside the
/// screen is `refused`: nothing is there, and the server would put the
/// pointer at the nearest edge instead.
pub(crate) fn on_screen(x: i32, y: i32, (width, height): (u16, u16)) -> Result<(i16, i16), Error> {
    let inside = |at: i32, size: u16| {
        let at = i16::try_from(at).ok()?;
        (0..i32::from(size)).contains(&i32::from(at)).then_some(at)
    };
    match (inside(x, width), inside(y, height)) {
        (Some(x), Some(y)) => Ok((x, y)),
        (None, _) | (_, None) => Err(Error::new(
            ErrorCode::Refused,
            format!("the point ({x}, {y}) is on no display, so the pointer cannot go there"),
        )),
    }
}

/// The button an app sees for `button`.
pub(crate) const fn logical(button: Button) -> u8 {
    match button {
        Button::Left => 1,
        Button::Middle => 2,
        Button::Right => 3,
    }
}

/// The button an app sees for one notch of the wheel.
pub(crate) const fn notch(direction: Direction) -> u8 {
    match direction {
        Direction::Up => 4,
        Direction::Down => 5,
        Direction::Left => 6,
        Direction::Right => 7,
    }
}

/// The button to post so that an app sees `logical`: the server passes
/// what is posted through its pointer mapping, which a left-handed setup
/// has swapped.
fn wired(desktop: &Desktop, logical: u8) -> Result<u8, Error> {
    let asked = desktop.conn().get_pointer_mapping().map_err(lost)?;
    let map = asked.reply().map_err(lost)?.map;
    physical(&map, logical).ok_or_else(|| {
        Error::new(
            ErrorCode::Unsupported,
            format!("the pointer of this X server has no button that acts as button {logical}"),
        )
    })
}

/// The button that `map` turns into `logical`. `map` holds, for each
/// button from 1 up, what an app sees for it.
pub(crate) fn physical(map: &[u8], logical: u8) -> Option<u8> {
    let at = map.iter().position(|seen| *seen == logical)?;
    u8::try_from(at + 1).ok()
}

/// The server's name for `key`. `unsupported` for a character whose key
/// depends on the keyboard layout, as on Windows; a type line types any
/// character.
pub(crate) fn keysym(key: InputKey) -> Result<u32, Error> {
    let named = match key {
        InputKey::Modifier(Modifier::Ctrl) => 0xffe3,
        InputKey::Modifier(Modifier::Shift) => 0xffe1,
        InputKey::Modifier(Modifier::Alt) => 0xffe9,
        InputKey::Modifier(Modifier::Meta) => 0xffeb,
        // A letter or a digit is named by its own code, the letter in
        // lower case.
        InputKey::Key(Key::Char(c)) if c.is_ascii_alphanumeric() => {
            u32::from(c.to_ascii_lowercase())
        }
        InputKey::Key(Key::Named(NamedKey::F(number))) if (1..=24).contains(&number) => {
            0xffbe + u32::from(number) - 1
        }
        InputKey::Key(key @ (Key::Char(_) | Key::Named(NamedKey::F(_)))) => {
            return Err(Error::new(
                ErrorCode::Unsupported,
                format!(
                    "on Linux a key line presses a named key, a letter from a to z or a digit, \
                     and `{key}` is none of them"
                ),
            ));
        }
        InputKey::Key(Key::Named(NamedKey::Enter)) => 0xff0d,
        InputKey::Key(Key::Named(NamedKey::Tab)) => 0xff09,
        InputKey::Key(Key::Named(NamedKey::Escape)) => 0xff1b,
        InputKey::Key(Key::Named(NamedKey::Space)) => 0x0020,
        InputKey::Key(Key::Named(NamedKey::Backspace)) => 0xff08,
        InputKey::Key(Key::Named(NamedKey::Delete)) => 0xffff,
        InputKey::Key(Key::Named(NamedKey::Insert)) => 0xff63,
        InputKey::Key(Key::Named(NamedKey::Home)) => 0xff50,
        InputKey::Key(Key::Named(NamedKey::End)) => 0xff57,
        InputKey::Key(Key::Named(NamedKey::PageUp)) => 0xff55,
        InputKey::Key(Key::Named(NamedKey::PageDown)) => 0xff56,
        InputKey::Key(Key::Named(NamedKey::Up)) => 0xff52,
        InputKey::Key(Key::Named(NamedKey::Down)) => 0xff54,
        InputKey::Key(Key::Named(NamedKey::Left)) => 0xff51,
        InputKey::Key(Key::Named(NamedKey::Right)) => 0xff53,
    };
    Ok(named)
}

/// The key of the server's keyboard that is `key`, as its layout is right
/// now: the layout is read at each press, since the person may change it.
pub(crate) fn keycode(desktop: &Desktop, key: InputKey) -> Result<u8, Error> {
    let name = keysym(key)?;
    let setup = desktop.conn().setup();
    let (first, last) = (setup.min_keycode, setup.max_keycode);
    let count = last.saturating_sub(first).saturating_add(1);
    let asked = desktop.conn().get_keyboard_mapping(first, count);
    let layout = asked.map_err(lost)?.reply().map_err(lost)?;
    let per = usize::from(layout.keysyms_per_keycode);
    code_of(&layout.keysyms, per, first, name).ok_or_else(|| {
        Error::new(
            ErrorCode::Unsupported,
            format!(
                "the keyboard layout of this X server has no key that gives the keysym \
                 {name:#x} with nothing held, so pressing one would type something else"
            ),
        )
    })
}

/// The code of the key that gives `name` with nothing held in `layout`,
/// which lists `per` names for each key from the code `first` up. A key
/// that gives the name only with shift held or in another group is no
/// key for it: pressed alone it gives another name, as the key of `1`
/// gives `&` on a French keyboard.
pub(crate) fn code_of(layout: &[u32], per: usize, first: u8, name: u32) -> Option<u8> {
    if per == 0 {
        return None;
    }
    let mut keys = layout.chunks(per);
    let at = keys.position(|names| names.first() == Some(&name))?;
    first.checked_add(u8::try_from(at).ok()?)
}
