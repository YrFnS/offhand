//! Where a posted click goes, and as which messages: the two of a left
//! click to the innermost window at the point, or, on an item of a classic
//! menu bar, the one system command that opens the item's menu.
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

use offhand_core::error::{Error, ErrorCode};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GetAncestor, GetClassNameW, GetClientRect, GetMenu, GetMenuBarInfo, GetMenuItemCount,
    GetMenuStringW, HMENU, MENUBARINFO, MF_BYPOSITION, MenuItemFromPoint, OBJID_CLIENT, SC_KEYMENU,
    WM_SYSCOMMAND, WindowFromPoint,
};

use super::{Message, clicked, error, place, shows};

/// The most UTF-16 units read of one menu bar item's label.
const LABEL_UNITS: usize = 256;

/// How the class of every window that WPF draws begins.
const WPF: &str = "HwndWrapper[";

/// True for a window that WPF draws, by the class it registers for each.
pub(crate) fn is_wpf(window: HWND) -> bool {
    let mut class = [0; WPF.len() + 1];
    // SAFETY: the call fills no more than the array it is handed, and
    // answers 0 for a handle that names no window.
    let read = unsafe { GetClassNameW(window, &mut class) };
    String::from_utf16_lossy(&class[..read as usize]) == WPF
}

/// The window that takes a click at the screen point (`x`, `y`), which
/// must be `window` or inside it, and the messages of the click.
pub(super) fn click(window: HWND, x: i32, y: i32) -> Result<(HWND, Vec<Message>), Error> {
    // SAFETY: the first call takes the point by value and returns null
    // where no window is; a handle that names no window makes the second
    // return null.
    let (at, top) = unsafe {
        let at = WindowFromPoint(POINT { x, y });
        (at, GetAncestor(at, GA_ROOT))
    };
    shows(top, window, (x, y))?;
    if is_menu(at) {
        return Ok((at, clicked(screen(POINT { x, y })).to_vec()));
    }
    let (mut point, mut client) = (POINT { x, y }, RECT::default());
    // SAFETY: each pointer is to a local the call fills, and `at` is the
    // window Windows just named.
    let read = unsafe {
        ScreenToClient(at, &raw mut point).as_bool() && GetClientRect(at, &raw mut client).is_ok()
    };
    if let Some(place) = place(point, client).filter(|_| read) {
        return Ok((at, clicked(place).to_vec()));
    }
    // On the frame. A menu bar is the top-level window's own.
    if let Some(key) = Some(at)
        .filter(|at| *at == top)
        .and_then(|at| bar_key(at, x, y))
    {
        return Ok((at, vec![opens(key)]));
    }
    Err(error(
        ErrorCode::Unsupported,
        format!(
            "the point ({x}, {y}) is on the frame of its window (a title bar, a border), which \
             takes no posted click. No click was posted"
        ),
    ))
}

/// True when `window` is the window of an open menu: Windows names the
/// menu it shows. Nothing is asked of the window's app.
pub(crate) fn is_menu(window: HWND) -> bool {
    let mut shown = MENUBARINFO {
        cbSize: size_of::<MENUBARINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: the pointer is to `shown`, which says its own size and which
    // the call fills; a handle that names no window makes it fail.
    let read = unsafe { GetMenuBarInfo(window, OBJID_CLIENT, 0, &raw mut shown) };
    read.is_ok() && !shown.hMenu.is_invalid()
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
