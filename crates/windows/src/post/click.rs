//! Where a posted click goes, and as which messages: the two of a
//! click to the innermost window at the point, or, for a plain one on an
//! item of a classic menu bar, the one system command that opens the
//! item's menu. And the same of the wheel.
//!
//! What ran, on the agent's own desktop, on System Information, whose menu
//! bar is one Windows draws on the window's frame:
//!
//! - An item of that bar offers UI Automation's expand action and no
//!   press. Expanding it, and the default action of the older
//!   accessibility interface, both answered "invalid operation" at once
//!   and opened nothing. `WM_NCLBUTTONDOWN` on the item, with and without
//!   the button going up, was queued and opened nothing. `WM_SYSCOMMAND`
//!   with `SC_KEYMENU` and the item's letter opened its menu within 20 ms:
//!   no key is posted, no modifier is held, and the person's front window
//!   stayed where it was. That letter is the one the menu itself gives the
//!   item, read from the menu and not from a name.
//! - The open menu is a top-level window of its own. Pressing one of its
//!   items through UI Automation answered success and did nothing. A click
//!   posted to it with the point in its client coordinates closed the menu
//!   and chose nothing; with the point in screen coordinates it chose the
//!   item, which is how a menu reads the point of a mouse message.
//!
//! So a window that is a menu (Windows says which menu it shows) gets the
//! click with a screen point, and any other window with a client point.
//!
//! What ran on a WPF window: with the window away from the top left corner
//! of the screen, no click reached the app; over the corner every kind of
//! click did, and the wheel once a move to its point went first. WPF asks
//! for the pointer's place, gets none on this desktop, and drops a mouse
//! message when the corner it then takes shows another window. A posted
//! drag arrived there with the button read as up.

use std::iter::repeat_n;

use offhand_core::actions::{Button, Direction};
use offhand_core::error::{Error, ErrorCode};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::WindowsAndMessaging::{
    CS_DBLCLKS, GA_ROOT, GCL_STYLE, GetAncestor, GetClassLongW, GetClassNameW, GetClientRect,
    GetMenu, GetMenuItemCount, GetMenuStringW, HMENU, IsWindowVisible, MF_BYPOSITION,
    MenuItemFromPoint, SC_KEYMENU, WHEEL_DELTA, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MBUTTONDBLCLK, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_RBUTTONDBLCLK, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSCOMMAND, WindowFromPoint,
};

use super::{Message, error, held};
use crate::platform::menu::{in_a_menu, thread_of};

/// The most UTF-16 units read of one menu bar item's label.
const LABEL_UNITS: usize = 256;

/// How the class of every window that WPF draws begins.
const WPF: &str = "HwndWrapper[";

/// The class of every window that shows a menu.
const MENU: &str = "#32768";

/// The `wParam` of a mouse message while the left button is down.
pub(super) const LEFT_DOWN: usize = 1;

/// True for a window that WPF draws, by the class it registers for each.
pub(crate) fn is_wpf(window: HWND) -> bool {
    let mut class = [0; WPF.len() + 1];
    // SAFETY: the call fills no more than the array it is handed, and
    // answers 0 for a handle that names no window.
    let read = unsafe { GetClassNameW(window, &mut class) };
    String::from_utf16_lossy(&class[..read as usize]) == WPF
}

/// The innermost window at the screen point (`x`, `y`), which must be
/// `window` or inside it, and one that hears a posted mouse message. A
/// window that a dialog of its app has disabled would hear one, where a
/// hand on a mouse reaches nothing, so that is `refused`. WPF drops one
/// unless its window shows where the pointer is, and on a desktop with no
/// pointer it takes that to be the corner of the screen.
pub(super) fn innermost(window: HWND, x: i32, y: i32) -> Result<HWND, Error> {
    // SAFETY: the call takes the handle by value, whatever it names.
    if !unsafe { IsWindowEnabled(window) }.as_bool() {
        return Err(error(
            ErrorCode::Refused,
            "the window takes no click while a dialog of its app is open. Nothing was posted. \
             Answer that dialog first",
        ));
    }
    // SAFETY: the first call takes the point by value and returns null
    // where no window is; a handle that names no window makes the second
    // return null.
    let (at, top) = unsafe {
        let at = WindowFromPoint(POINT { x, y });
        (at, GetAncestor(at, GA_ROOT))
    };
    shows(top, window, (x, y))?;
    // SAFETY: as for the first of the two calls above.
    if is_wpf(at) && unsafe { WindowFromPoint(POINT::default()) } != at {
        return Err(error(
            ErrorCode::Unsupported,
            "a WPF app, as this is, takes a posted click or wheel only in a window that covers \
             the top left corner of the screen. Nothing was posted. Run `window maximize`, \
             observe, and run the line again",
        ));
    }
    Ok(at)
}

/// `refused` unless `top`, the top-level window that shows at the screen
/// point (`x`, `y`), is `window`.
pub(crate) fn shows(top: HWND, window: HWND, (x, y): (i32, i32)) -> Result<(), Error> {
    if held(top, window) {
        return Ok(());
    }
    Err(error(
        ErrorCode::Refused,
        format!(
            "the session's window is not what shows at the point ({x}, {y}): another window is \
             on top there, or none is there. No click was posted"
        ),
    ))
}

/// The `lParam` of a mouse message at `point` of a window whose client
/// area is `client`: x in the low 16 bits and y in the next. None for a
/// point outside the client area.
pub(crate) fn place(point: POINT, client: RECT) -> Option<isize> {
    let inside = (0..client.right).contains(&point.x) && (0..client.bottom).contains(&point.y);
    inside.then_some(((point.y as isize) << 16) | (point.x as isize & 0xFFFF))
}

/// Where `at`, a window, has the screen point (`x`, `y`), as the `lParam`
/// of a mouse message for it: a menu's window reads a point of the screen,
/// and any other one of its client area. None for a point outside that.
pub(crate) fn place_in(at: HWND, x: i32, y: i32) -> Option<isize> {
    if is_menu(at) {
        return Some(screen(POINT { x, y }));
    }
    let (mut point, mut client) = (POINT { x, y }, RECT::default());
    // SAFETY: each pointer is to a local the call fills, and a handle that
    // names no window makes both fail.
    let read = unsafe {
        ScreenToClient(at, &raw mut point).as_bool() && GetClientRect(at, &raw mut client).is_ok()
    };
    place(point, client).filter(|_| read)
}

/// The window that takes a click at the screen point (`x`, `y`), which
/// must be `window` or inside it, and the messages of the click.
pub(super) fn click(
    window: HWND,
    (x, y): (i32, i32),
    button: Button,
    double: bool,
) -> Result<(HWND, Vec<Message>), Error> {
    let at = innermost(window, x, y)?;
    if let Some(place) = place_in(at, x, y) {
        // Windows makes the second press of a double click another message
        // only for a window whose class asks for it.
        // SAFETY: the call takes the handle by value, and answers 0 for one
        // that names no window.
        let asks = |at| unsafe { GetClassLongW(at, GCL_STYLE) } & CS_DBLCLKS.0 != 0;
        let messages = if double && asks(at) {
            clicked_again(place, button)
        } else {
            clicked(place, button)
        };
        return Ok((at, messages.to_vec()));
    }
    // On the frame. A menu bar is the top-level window's own.
    if let Some(key) = Some(at)
        .filter(|at| *at == window && button == Button::Left && !double)
        .and_then(|at| bar_key(at, x, y))
    {
        return Ok((at, vec![opens(key)]));
    }
    Err(on_the_frame(x, y))
}

/// What a press at a point of a window's frame is answered with.
pub(super) fn on_the_frame(x: i32, y: i32) -> Error {
    error(
        ErrorCode::Unsupported,
        format!(
            "the point ({x}, {y}) is on the frame of its window (a title bar, a border), which \
             takes no posted click. No click was posted"
        ),
    )
}

/// The two messages of a click with `button` at `place`, a point as the
/// window reads it: the button goes down, held, then up.
pub(crate) const fn clicked(place: isize, button: Button) -> [Message; 2] {
    let (down, held, up) = match button {
        Button::Left => (WM_LBUTTONDOWN, LEFT_DOWN, WM_LBUTTONUP),
        Button::Right => (WM_RBUTTONDOWN, 2, WM_RBUTTONUP),
        Button::Middle => (WM_MBUTTONDOWN, 0x10, WM_MBUTTONUP),
    };
    [(down, held, place), (up, 0, place)]
}

/// The two messages of the second click of a double click, for a window
/// whose class asks to be told of one. Any other gets a click like the
/// first, as from a mouse, and tells the two by the time between them.
pub(crate) const fn clicked_again(place: isize, button: Button) -> [Message; 2] {
    let [down, up] = clicked(place, button);
    let twice = match button {
        Button::Left => WM_LBUTTONDBLCLK,
        Button::Right => WM_RBUTTONDBLCLK,
        Button::Middle => WM_MBUTTONDBLCLK,
    };
    [(twice, down.1, place), up]
}

/// The window that takes the wheel at the screen point (`x`, `y`), which
/// must be `window` or inside it, and a message for each of `amount`
/// notches, as a wheel makes them. The point of each is the screen's, so
/// the wheel turns over a scroll bar on a window's frame too. A move to
/// the point goes first, as with a hand: WPF turns nothing without one.
pub(super) fn wheel(
    window: HWND,
    (x, y): (i32, i32),
    direction: Direction,
    amount: u32,
) -> Result<(HWND, Vec<Message>), Error> {
    let at = innermost(window, x, y)?;
    let there = place_in(at, x, y).map(|place| (WM_MOUSEMOVE, 0, place));
    let notch = turned(direction, screen(POINT { x, y }));
    let notches = repeat_n(notch, amount as usize);
    Ok((at, there.into_iter().chain(notches).collect()))
}

/// `refused` when the wheel would choose something (`chooses`), as over a
/// closed list, where each notch chose the next option with no press on it.
pub(crate) fn turns(chooses: windows::core::Result<bool>) -> Result<(), Error> {
    let chooses = chooses.map_err(|failed| super::uia(failed, "say what the wheel would turn"))?;
    if !chooses {
        return Ok(());
    }
    Err(error(
        ErrorCode::Refused,
        "a closed list is at this point, and the wheel, which would choose another of its \
         options, was not turned there. `set #N \"name\"` chooses one, with the number of the list, and the \
         wheel at a pixel beside it scrolls what is behind it",
    ))
}

/// The message of one notch of the wheel at `place`, a point of the
/// screen: how far it turned is the signed upper half of the `wParam`.
pub(crate) const fn turned(direction: Direction, place: isize) -> Message {
    let (message, forward) = match direction {
        Direction::Up => (WM_MOUSEWHEEL, true),
        Direction::Down => (WM_MOUSEWHEEL, false),
        Direction::Right => (WM_MOUSEHWHEEL, true),
        Direction::Left => (WM_MOUSEHWHEEL, false),
    };
    let notch = WHEEL_DELTA as u16;
    let notch = if forward { notch } else { notch.wrapping_neg() };
    (message, (notch as usize) << 16, place)
}

/// True when `window` is the window of an open menu: one that shows, of
/// the class Windows keeps for a menu (learn.microsoft.com, "About Window
/// Classes"), in a thread that has a menu open. Windows knows all three
/// without the window's app, so one that does not answer holds nothing up.
/// `GetMenuBarInfo`, which names the menu such a window shows, waits for the
/// thread of the window it is asked about.
pub(crate) fn is_menu(window: HWND) -> bool {
    // Room for one unit more than the name, so a longer class is not it.
    let mut class = [0; MENU.len() + 2];
    // SAFETY: the first call fills no more than the room it is handed, and
    // each answers 0 for a handle that names no window.
    let (read, shows) = unsafe { (GetClassNameW(window, &mut class), IsWindowVisible(window)) };
    let class = String::from_utf16_lossy(&class[..read as usize]);
    let flags = || thread_of(window).map(|thread| thread.flags.0);
    of_a_menu(&class, shows.as_bool(), flags)
}

/// `is_menu` by what Windows said of a window: its class, whether it shows
/// and, asked for only then, the flags of its thread. An app can make a
/// window of a menu's class as of any other, so the class alone tells none.
pub(super) fn of_a_menu(class: &str, shows: bool, flags: impl FnOnce() -> Option<u32>) -> bool {
    shows && class == MENU && flags().is_some_and(in_a_menu)
}

/// The `lParam` of a mouse message at the screen point `point`: x in the
/// low 16 bits and y in the next, each as a signed 16-bit number.
pub(crate) const fn screen(point: POINT) -> isize {
    (((point.y as u16 as u32) << 16) | point.x as u16 as u32) as i32 as isize
}

/// The message that opens the menu of the menu bar item with the key `key`.
pub(crate) const fn opens(key: u16) -> Message {
    (WM_SYSCOMMAND, SC_KEYMENU as usize, key as isize)
}

/// The key of the item of `window`'s menu bar at the screen point (`x`,
/// `y`). None when the window has no such bar, when the point is on none
/// of its items, and when no key opens that item alone (`key`).
fn bar_key(window: HWND, x: i32, y: i32) -> Option<u16> {
    // SAFETY: the call takes the handle by value and returns null for a
    // window with no menu bar.
    let menu = unsafe { GetMenu(window) };
    if menu.is_invalid() {
        return None;
    }
    // SAFETY: both handles are taken by value, and the call answers -1 for
    // a point on no item and for a handle that names no menu.
    let at = unsafe { MenuItemFromPoint(Some(window), menu, POINT { x, y }) };
    // SAFETY: the call takes the handle by value; -1 for one that names no menu.
    let items = unsafe { GetMenuItemCount(Some(menu)) };
    let labels: Vec<String> = (0..items.max(0)).map(|item| label(menu, item)).collect();
    key(&labels, usize::try_from(at).ok()?)
}

/// The label of item `item` of `menu`, as the menu has it, with the `&`
/// that marks its key. Empty for an item that is drawn and has no text.
fn label(menu: HMENU, item: i32) -> String {
    let mut text = [0_u16; LABEL_UNITS];
    // SAFETY: the call writes only inside the slice it is given.
    let length = unsafe { GetMenuStringW(menu, item as u32, Some(&mut text), MF_BYPOSITION) };
    String::from_utf16_lossy(&text[..usize::try_from(length).unwrap_or(0).min(LABEL_UNITS)])
}

/// The key a menu gives an item with the label `label`: the character
/// after a single `&`, or with none the first, in lower case.
fn key_of(label: &str) -> Option<char> {
    let mut rest = label.chars();
    let mut marked = None;
    while let Some(character) = rest.next() {
        if character == '&' {
            match rest.next() {
                // Two of them are the character itself.
                Some('&') => {}
                other => {
                    marked = other;
                    break;
                }
            }
        }
    }
    let key = marked.or_else(|| label.chars().next())?;
    key.to_lowercase().next()
}

/// The key that opens item `at` of a menu bar whose items have `labels`,
/// as one UTF-16 unit. None for an item with no text, and when another
/// item of the bar has the same key: the key would then not open this one.
/// None for a space and for `-` too: with those two the system command
/// names the window's own menu and that of a child window, and no item of
/// the bar.
pub(crate) fn key(labels: &[String], at: usize) -> Option<u16> {
    let wanted = key_of(labels.get(at)?).filter(|key| !matches!(key, ' ' | '-'))?;
    let same = labels.iter().filter(|label| key_of(label) == Some(wanted));
    let mut units = [0; 2];
    match wanted.encode_utf16(&mut units) {
        [unit] if same.count() == 1 => Some(*unit),
        _ => None,
    }
}
