//! `TreeReader::above`. What it makes of what it read is told with plain
//! values. What it reads is told in a test of the desktop set, on a desktop
//! of the test's own: above an item of a list box and of a combo box with
//! its list shown, as Windows makes them, in a window of this test's, and
//! above one of a list box in a window that one owns. Their thread answers
//! while the test asks, as an app's does.

use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::StationsAndDesktops::{GetThreadDesktop, HDESK, SetThreadDesktop};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, TreeScope_Descendants, UIA_ComboBoxControlTypeId,
    UIA_ListItemControlTypeId, UIA_NamePropertyId, UIA_PaneControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CB_ADDSTRING, CBS_SIMPLE, CreateWindowExW, DestroyWindow, DispatchMessageW, GetMessageW,
    LB_ADDSTRING, MSG, PostMessageW, SendMessageW, WINDOW_STYLE, WM_CLOSE, WS_CHILD,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE,
};
use windows::core::{PCWSTR, w};

use super::above::told;
use super::asked::properties;
use super::held_tests::one_reader;
use crate::WindowsPlatform;
use crate::behind::Above;

/// Above an item of a list of Windows in the window acted on, which has
/// no owner: UI Automation stands in for the list.
const PLAIN: Above = Above {
    combo_box: false,
    in_window: true,
    owned: false,
    own_provider: false,
};

#[test]
fn what_was_read_above_an_element_says_a_combo_box_another_window_and_an_owner() {
    let at = |number: usize| HWND(number as *mut _);
    let (here, none) = ((at(7), at(7)), at(0));
    assert_eq!(told(None, here, none, false), PLAIN);
    // The walk up ended at the desktop: no combo box is above.
    let desktop = Some(UIA_PaneControlTypeId.0);
    assert_eq!(told(desktop, here, none, false), PLAIN);
    let in_a_combo_box = Above {
        combo_box: true,
        ..PLAIN
    };
    let combo_box = Some(UIA_ComboBoxControlTypeId.0);
    assert_eq!(told(combo_box, here, none, false), in_a_combo_box);
    let elsewhere = Above {
        in_window: false,
        ..PLAIN
    };
    assert_eq!(told(None, (at(8), at(7)), none, false), elsewhere);
    // Windows names an owner of the window acted on.
    let owned = Above {
        owned: true,
        ..PLAIN
    };
    assert_eq!(told(None, here, at(9), false), owned);
    let answers_itself = Above {
        own_provider: true,
        ..PLAIN
    };
    assert_eq!(told(None, here, none, true), answers_itself);
}

/// A window of `class` that takes no focus: a part of `parent`, or one it
/// owns when `style` makes no part of it, or far outside every display.
fn made(class: PCWSTR, style: WINDOW_STYLE, parent: Option<HWND>) -> HWND {
    let place = if parent.is_some() { 0 } else { -30_000 };
    let style = style | WS_VISIBLE;
    let extended = WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
    // SAFETY: the class is a literal that ends in a zero, and every other
    // argument is a value or none.
    let made = unsafe {
        CreateWindowExW(
            extended, class, None, style, place, place, 200, 90, parent, None, None, None,
        )
    };
    made.expect("Windows makes the window")
}

/// A part of `window` of `class` that holds one item, called `item`.
fn holding(window: HWND, class: PCWSTR, style: i32, add: u32, item: PCWSTR) {
    let part = made(class, WINDOW_STYLE(style as u32) | WS_CHILD, Some(window));
    // SAFETY: the window is this thread's own, and the text is a literal
    // that ends in a zero.
    unsafe { SendMessageW(part, add, Some(WPARAM(0)), Some(LPARAM(item.0 as isize))) };
}

/// A window with a list box and a combo box in it, one more window, and a
/// third that the first owns, with a list box in it, on the desktop
/// `desktop`, which the caller is on. Their thread answers for them until
/// the first is told to close.
fn app(desktop: usize) -> ([HWND; 3], JoinHandle<()>) {
    let (made_them, windows) = mpsc::channel();
    let runs = thread::spawn(move || {
        // A new thread is on the person's desktop.
        // SAFETY: the caller keeps the handle open until this thread has
        // ended, and this thread has no window or hook yet.
        unsafe { SetThreadDesktop(HDESK(desktop as *mut _)) }.expect("the thread changes desktop");
        let window = made(w!("STATIC"), WS_POPUP, None);
        let other = made(w!("STATIC"), WS_POPUP, None);
        holding(window, w!("LISTBOX"), 0, LB_ADDSTRING, w!("of a list box"));
        let (class, add) = (w!("COMBOBOX"), CB_ADDSTRING);
        holding(window, class, CBS_SIMPLE, add, w!("of a combo box"));
        let owned = made(w!("STATIC"), WS_POPUP, Some(window));
        let (class, add) = (w!("LISTBOX"), LB_ADDSTRING);
        holding(owned, class, 0, add, w!("of an owned window"));
        // The owned one first: Windows ends it with its owner.
        let all = [owned, window, other];
        let numbers = [window, other, owned].map(|made| made.0 as usize);
        made_them.send(numbers).expect("the test listens");
        let mut message = MSG::default();
        // SAFETY: the message is this thread's own to fill and hand on, and
        // so are the windows to end.
        unsafe {
            while GetMessageW(&raw mut message, None, 0, 0).0 > 0 && message.message != WM_CLOSE {
                DispatchMessageW(&raw const message);
            }
            for window in all {
                DestroyWindow(window).expect("it is there");
            }
        }
    });
    let made = windows.recv().expect("the windows are made");
    (made.map(|made| HWND(made as *mut _)), runs)
}

#[test]
#[ignore = "makes a desktop of its own and three windows on it"]
fn what_is_above_an_item_says_a_combo_box_and_another_window() {
    let _one = one_reader();
    let platform = WindowsPlatform::on_own_desktop(Duration::from_secs(3))
        .expect("Windows makes a desktop and UI Automation starts");
    let reader = &platform.reader;
    // SAFETY: the first call takes no argument and the second the id it gave.
    let desktop = unsafe { GetThreadDesktop(GetCurrentThreadId()) };
    let desktop = desktop.expect("the thread is on a desktop");
    let ([window, other, owned], app) = app(desktop.0 as usize);
    let item = |of: HWND, name: &str| -> IUIAutomationElement {
        // SAFETY: the reader's objects are live, the window is there and
        // the variant outlives the call.
        let found = unsafe {
            let root = reader.automation.ElementFromHandle(of);
            let named =
                (reader.automation).CreatePropertyCondition(UIA_NamePropertyId, &name.into());
            let root = root.expect("the window is an element");
            root.FindFirst(
                TreeScope_Descendants,
                &named.expect("a name is a condition"),
            )
        };
        let found = found.unwrap_or_else(|error| panic!("no item {name}: {error}"));
        let read = reader.refresh(&found).expect("the item is read");
        // SAFETY: `read` is a live COM object, which is all the call needs.
        let kind = unsafe { read.CachedControlType() }.expect("the item says what it is");
        assert_eq!(kind, UIA_ListItemControlTypeId, "{name}");
        read
    };
    let in_list = item(window, "of a list box");
    let in_combo = item(window, "of a combo box");
    let in_owned = item(owned, "of an owned window");
    let above = [
        reader.above(&in_list, window),
        reader.above(&in_list, other),
        reader.above(&in_combo, window),
        reader.above(&in_owned, owned),
    ];
    // Windows made both, which is no framework of `behind::PRESSED_BEHIND`.
    let of_a_pair = [&in_list, &in_combo].map(|of| properties(of).map(|read| read.pressed_behind));
    // SAFETY: the call takes its arguments by value.
    let closed = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    closed.expect("the window is there");
    app.join().expect("the app ends");
    println!(
        "RAN: on a desktop of the test's own, above an item of a list box of Windows: {:?}; \
         were another window acted on: {:?}; above an item of a combo box: {:?}; above an item \
         of a list box in a window that the first owns: {:?}; of a pair of the list: \
         {of_a_pair:?}",
        above[0], above[1], above[2], above[3]
    );
    let elsewhere = Above {
        in_window: false,
        ..PLAIN
    };
    let in_a_combo_box = Above {
        combo_box: true,
        ..PLAIN
    };
    let in_an_owned_window = Above {
        owned: true,
        ..PLAIN
    };
    let read = [PLAIN, elsewhere, in_a_combo_box, in_an_owned_window].map(Some);
    assert_eq!(above, read);
    assert_eq!(of_a_pair, [Ok(false), Ok(false)]);
}
