//! Real input: the events drive mode posts, through `SendInput`.
//!
//! An event enters the input stream as if the person's own mouse or
//! keyboard had made it, and goes to whatever is in front. Core reads the
//! window in front before it calls, and owns the release of every key and
//! button it presses; a `Text` presses and releases its own keys here.
//!
//! Windows drops input meant for a window of a higher integrity level (one
//! of a program run as administrator, when offhand is not), and by its
//! documentation neither the count `SendInput` returns nor the last error
//! says so. An event Windows did not take is an error here; an event it
//! took and then dropped is not seen.
//!
//! Every event posted here carries `person::MARK`, by which the watch for
//! the person's own input knows it as offhand's.

use std::thread::sleep;
use std::time::Duration;

use offhand_core::actions::{Button, Direction, Key, NamedKey};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{InputEvent, InputKey, Modifier};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MOUSEEVENTF_ABSOLUTE,
    MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN,
    MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_WHEEL, MOUSEINPUT, SendInput, VIRTUAL_KEY, VK_CONTROL,
    VK_LWIN, VK_MENU, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_SWAPBUTTON,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, WHEEL_DELTA,
};

use crate::person::MARK;
use crate::post::click::turns;
use crate::watch::virtual_key;

/// The rectangle around every display, in the pixels the pointer moves in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Desktop {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Desktop {
    fn now() -> Self {
        // SAFETY: the call takes an index by value and no pointer.
        let metric = |index| unsafe { GetSystemMetrics(index) };
        Self {
            x: metric(SM_XVIRTUALSCREEN),
            y: metric(SM_YVIRTUALSCREEN),
            width: metric(SM_CXVIRTUALSCREEN),
            height: metric(SM_CYVIRTUALSCREEN),
        }
    }
}

/// Posts `event`. `pause` is the wait after each character of a `Text`,
/// the last one too: core sends a text one character to an event, and the
/// wait has to separate those as well. A character or a key is `refused`
/// while a modifier is down that is not offhand's own (`modifiers`), and a
/// notch of the wheel where it `chooses` from a closed list at the point.
pub(crate) fn post(event: &InputEvent, pause: Duration, chooses: Chooses) -> Result<(), Error> {
    crate::modifiers::posting(event, || unguarded(event, pause, chooses))
}

/// Whether the wheel would choose at a point (`TreeReader::wheel_chooses`).
type Chooses<'a> = &'a dyn Fn(i32, i32) -> windows::core::Result<bool>;

fn unguarded(event: &InputEvent, pause: Duration, chooses: Chooses) -> Result<(), Error> {
    match event {
        InputEvent::PointerMove { x, y } => send(&[mouse(pointer(*x, *y, Desktop::now())?)]),
        InputEvent::ButtonDown(button) => send(&[mouse(pressed(*button, true, swapped()))]),
        InputEvent::ButtonUp(button) => send(&[mouse(pressed(*button, false, swapped()))]),
        InputEvent::Wheel { direction, amount } => {
            // One event for each notch, as a wheel makes them: some apps
            // count the events and not the distance one of them carries.
            let turn = [mouse(notch(*direction))];
            let mut at = POINT::default();
            // SAFETY: the pointer is to a local the call fills.
            let chooses =
                || unsafe { GetCursorPos(&raw mut at) }.and_then(|()| chooses(at.x, at.y));
            turn_each(*amount, chooses, || send(&turn))
        }
        InputEvent::KeyDown(key) => send(&[keyboard(stroke(*key, false)?)]),
        InputEvent::KeyUp(key) => send(&[keyboard(stroke(*key, true)?)]),
        InputEvent::Text(text) => {
            // The whole text is laid out first, so a character that cannot
            // be typed stops the line with nothing typed.
            paced(&typed(text)?, pause, character)
        }
    }
}

/// Sends `amount` notches of the wheel through `send`, each only where it
/// `chooses` nothing (`turns`): it goes to what is under the pointer by then,
/// and the notch before can have moved a closed list there.
pub(crate) fn turn_each(
    amount: u32,
    mut chooses: impl FnMut() -> windows::core::Result<bool>,
    mut send: impl FnMut() -> Result<(), Error>,
) -> Result<(), Error> {
    (0..amount).try_for_each(|_| turns(chooses()).and_then(|()| send()))
}

/// Sends each character of `characters` through `send` and waits `pause`
/// after it. The first one that fails ends the text there.
pub(crate) fn paced(
    characters: &[Vec<KEYBDINPUT>],
    pause: Duration,
    mut send: impl FnMut(&[KEYBDINPUT]) -> Result<(), Error>,
) -> Result<(), Error> {
    characters.iter().try_for_each(|strokes| {
        send(strokes)?;
        sleep(pause);
        Ok(())
    })
}

/// Posts the presses and releases of one character in one call, so that
/// nothing the person types lands between them.
fn character(strokes: &[KEYBDINPUT]) -> Result<(), Error> {
    let inputs: Vec<INPUT> = strokes.iter().copied().map(keyboard).collect();
    send(&inputs).inspect_err(|_| {
        // Windows may have taken a press and not its release, and nothing
        // but this function knows of the key. A spare release is harmless.
        let releases = strokes.iter().filter(|stroke| is_release(stroke));
        let releases: Vec<INPUT> = releases.copied().map(keyboard).collect();
        _ = send(&releases);
    })
}

fn is_release(stroke: &KEYBDINPUT) -> bool {
    stroke.dwFlags.contains(KEYEVENTF_KEYUP)
}

fn send(inputs: &[INPUT]) -> Result<(), Error> {
    // The size of one `INPUT`, 40 bytes at most, fits.
    let size = size_of::<INPUT>() as i32;
    // SAFETY: `inputs` is a live slice of whole `INPUT` values, each made
    // by `mouse` or `keyboard` with the type that matches the union field
    // it filled, and `size` is the size of one. The call only reads them.
    let taken = unsafe { SendInput(inputs, size) };
    all_taken(taken, inputs.len())
}

/// Fails unless Windows took every event of the `posted` it was given.
pub(crate) fn all_taken(taken: u32, posted: usize) -> Result<(), Error> {
    if usize::try_from(taken) == Ok(posted) {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::PermissionMissing,
        format!(
            "Windows took {taken} of the {posted} input events offhand posted, so input is \
             blocked: another program blocks it, or the window in front belongs to a program \
             run as administrator"
        ),
    ))
}

/// `event` as offhand's own: every mouse event posted goes through here.
pub(crate) fn mouse(event: MOUSEINPUT) -> INPUT {
    let mi = MOUSEINPUT {
        dwExtraInfo: MARK,
        ..event
    };
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi },
    }
}

/// `event` as offhand's own: every key event posted goes through here.
pub(crate) fn keyboard(event: KEYBDINPUT) -> INPUT {
    let ki = KEYBDINPUT {
        dwExtraInfo: MARK,
        ..event
    };
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki },
    }
}

/// The move of the pointer to the pixel (`x`, `y`) of `desktop`. Windows
/// takes a place on the desktop as two numbers from 0 to 65535, one across
/// its whole width and one down its whole height, whatever the displays in
/// it. A point outside the desktop is `refused`: nothing is there.
pub(crate) fn pointer(x: i32, y: i32, desktop: Desktop) -> Result<MOUSEINPUT, Error> {
    let across = scaled(x, desktop.x, desktop.width);
    let down = scaled(y, desktop.y, desktop.height);
    let (Some(dx), Some(dy)) = (across, down) else {
        return Err(Error::new(
            ErrorCode::Refused,
            format!("the point ({x}, {y}) is on no display, so the pointer cannot go there"),
        ));
    };
    Ok(MOUSEINPUT {
        dx,
        dy,
        dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
        ..Default::default()
    })
}

/// The pixel `at`, of the `size` pixels that begin at `start`, as a number
/// from 0 to 65535. None when the pixel is not one of them.
///
/// Microsoft documents the two ends of that range and not the rounding in
/// between. This takes Windows to turn the number back into a pixel as
/// `number * size / 65536`, rounded down, and sends the smallest number
/// that comes back as the pixel: the quotient rounded up. `tests/input.rs`
/// checks on a real desktop that the pointer arrives on the pixel.
pub(crate) fn scaled(at: i32, start: i32, size: i32) -> Option<i32> {
    let offset = i64::from(at) - i64::from(start);
    let size = i64::from(size);
    if !(0..size).contains(&offset) {
        return None;
    }
    i32::try_from((offset * 65536 + size - 1) / size).ok()
}

/// True when the person has swapped the left and right mouse buttons.
fn swapped() -> bool {
    // SAFETY: the call takes an index by value and no pointer.
    unsafe { GetSystemMetrics(SM_SWAPBUTTON) != 0 }
}

/// A press or a release of a mouse button, where the pointer is. `swapped`
/// says that the person has swapped the left and right buttons: Windows
/// then takes a posted left button for the right one, as it does the
/// mouse's own, so the other of the two is posted to get the one meant.
/// Microsoft's documentation does not say that of posted input and it was
/// not measured; other input tools swap the same way.
pub(crate) fn pressed(button: Button, down: bool, swapped: bool) -> MOUSEINPUT {
    let button = match (button, swapped) {
        (Button::Left, true) => Button::Right,
        (Button::Right, true) => Button::Left,
        (Button::Left | Button::Right, false) | (Button::Middle, _) => button,
    };
    let flags = match (button, down) {
        (Button::Left, true) => MOUSEEVENTF_LEFTDOWN,
        (Button::Left, false) => MOUSEEVENTF_LEFTUP,
        (Button::Right, true) => MOUSEEVENTF_RIGHTDOWN,
        (Button::Right, false) => MOUSEEVENTF_RIGHTUP,
        (Button::Middle, true) => MOUSEEVENTF_MIDDLEDOWN,
        (Button::Middle, false) => MOUSEEVENTF_MIDDLEUP,
    };
    MOUSEINPUT {
        dwFlags: flags,
        ..Default::default()
    }
}

/// One notch of the wheel, where the pointer is.
pub(crate) fn notch(direction: Direction) -> MOUSEINPUT {
    // Forward is away from the person, which scrolls up, and to the right.
    let (flags, forward) = match direction {
        Direction::Up => (MOUSEEVENTF_WHEEL, true),
        Direction::Down => (MOUSEEVENTF_WHEEL, false),
        Direction::Right => (MOUSEEVENTF_HWHEEL, true),
        Direction::Left => (MOUSEEVENTF_HWHEEL, false),
    };
    // The other way is a negative distance, which this unsigned field
    // holds as its two's complement.
    let distance = if forward {
        WHEEL_DELTA
    } else {
        WHEEL_DELTA.wrapping_neg()
    };
    MOUSEINPUT {
        mouseData: distance,
        dwFlags: flags,
        ..Default::default()
    }
}

/// A press or a release of one key, by its virtual-key code. `unsupported`
/// for a character that is neither a letter from a to z nor a digit: its
/// key depends on the keyboard layout. A `Text` types any character.
// shortcut: no scan code is sent, so a program that reads scan codes and
// not key codes (some games, a remote desktop) sees no key; fill `wScan`
// from `MapVirtualKeyW` when one is met.
pub(crate) fn stroke(key: InputKey, release: bool) -> Result<KEYBDINPUT, Error> {
    let (code, extended) = match key {
        InputKey::Modifier(Modifier::Ctrl) => (VK_CONTROL, false),
        InputKey::Modifier(Modifier::Shift) => (VK_SHIFT, false),
        InputKey::Modifier(Modifier::Alt) => (VK_MENU, false),
        InputKey::Modifier(Modifier::Meta) => (VK_LWIN, true),
        InputKey::Key(key) => code(key)?,
    };
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if release {
        flags |= KEYEVENTF_KEYUP;
    }
    Ok(KEYBDINPUT {
        wVk: code,
        dwFlags: flags,
        ..Default::default()
    })
}

/// The virtual-key code of `key`, and whether Windows calls the key
/// extended. `unsupported` for a key with no code of its own.
pub(crate) fn code(key: Key) -> Result<(VIRTUAL_KEY, bool), Error> {
    let code = virtual_key(key).and_then(|code| u16::try_from(code).ok());
    let code = code.ok_or_else(|| {
        Error::new(
            ErrorCode::Unsupported,
            format!(
                "on Windows a key line presses a named key, a letter from a to z or a digit, \
                 and `{key}` is none of them; a type line types any character"
            ),
        )
    })?;
    Ok((VIRTUAL_KEY(code), is_extended(key)))
}

/// True for a key Windows calls extended: the keys between the letters and
/// the number pad, which share their codes with keys of the number pad.
/// Without the mark Windows takes the press for the number pad's key.
const fn is_extended(key: Key) -> bool {
    match key {
        Key::Named(
            NamedKey::Delete
            | NamedKey::Insert
            | NamedKey::Home
            | NamedKey::End
            | NamedKey::PageUp
            | NamedKey::PageDown
            | NamedKey::Up
            | NamedKey::Down
            | NamedKey::Left
            | NamedKey::Right,
        ) => true,
        Key::Char(_)
        | Key::Named(
            NamedKey::Enter
            | NamedKey::Tab
            | NamedKey::Escape
            | NamedKey::Space
            | NamedKey::Backspace
            | NamedKey::F(_),
        ) => false,
    }
}

/// The key events that type `text`, one group for each character: every
/// press with its release. A character goes out as itself and not as a key,
/// so the keyboard layout has no say in it. A line break, however it is
/// spelled, is one press of Enter, the key that makes one.
///
/// `unsupported` for any other control character but a tab: an app may
/// read one as a key or a shortcut, and those are a `key` line's to press.
pub(crate) fn typed(text: &str) -> Result<Vec<Vec<KEYBDINPUT>>, Error> {
    let text = text.replace("\r\n", "\n");
    let strokes = |character: char| match character {
        '\n' | '\r' => {
            let enter = InputKey::Key(Key::Named(NamedKey::Enter));
            Ok(vec![stroke(enter, false)?, stroke(enter, true)?])
        }
        other if other.is_control() && other != '\t' => Err(Error::new(
            ErrorCode::Unsupported,
            format!(
                "a type line cannot send the control character {}; press its key with a key \
                 line",
                offhand_core::text::escape(other)
            ),
        )),
        other => Ok(unicode(other)),
    };
    text.chars().map(strokes).collect()
}

/// One character as itself: a press and a release for each of its UTF-16
/// units, so a character outside the first 65536 is two of each.
fn unicode(character: char) -> Vec<KEYBDINPUT> {
    let mut units = [0; 2];
    let unit = |unit: &u16, flags| KEYBDINPUT {
        wScan: *unit,
        dwFlags: flags,
        ..Default::default()
    };
    let taps = character.encode_utf16(&mut units).iter().flat_map(|code| {
        [
            unit(code, KEYEVENTF_UNICODE),
            unit(code, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP),
        ]
    });
    taps.collect()
}
