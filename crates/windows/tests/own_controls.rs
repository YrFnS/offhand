//! What the app of an older Windows control hears of an action, on a
//! desktop of offhand's own: a tab, a list box, a combo box and a list view
//! each tell their parent window as for a person's click, once, and a tab
//! its app does not let go of stays (`classic`).
//! Ignored by default; run it with
//! `cargo test -p offhand-windows --test own_controls -- --ignored --exact
//! the_app_hears_of_each_choice_once --nocapture`.
//!
//! The window is a stand-in with the controls of Windows itself: a copy of
//! this test program under another file name (offhand reads no window of
//! its own program), which joins the desktop the test made before it makes
//! a window. It writes each notice it gets into a label of its window.
//! Nothing comes onto the person's screen, and nothing posts input.

#![cfg(windows)]

#[allow(dead_code)]
mod own_desk;

use std::path::PathBuf;
use std::process::{Child, Command};
use std::thread::sleep;
use std::time::Duration;

use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, Platform, WindowHandle};
use offhand_windows::WindowsPlatform;
use own_desk::{all, desktops, find, in_front, runs, wait_for};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, LoadLibraryW};
use windows::Win32::System::StationsAndDesktops::{
    DESKTOP_CONTROL_FLAGS, DESKTOP_CREATEWINDOW, DESKTOP_ENUMERATE, DESKTOP_READOBJECTS,
    DESKTOP_WRITEOBJECTS, OpenDesktopW, SetThreadDesktop,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CB_ADDSTRING, CBS_DROPDOWN, CBS_DROPDOWNLIST, CreateWindowExW, DefWindowProcW,
    DispatchMessageW, GetDlgItem, GetMessageW, GetWindowTextW, HMENU, LB_ADDSTRING,
    LBS_EXTENDEDSEL, LBS_MULTIPLESEL, LBS_NOTIFY, MSG, RegisterClassW, SendMessageW,
    SetWindowTextW, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_COMMAND, WM_NOTIFY,
    WNDCLASSW, WS_CHILD, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};
use windows::core::{HSTRING, PCWSTR, w};

/// Set for the copy that is the stand-in: the desktop it goes to.
const DESKTOP: &str = "OFFHAND_TEST_CONTROLS_DESKTOP";
/// What the label starts with that lists the notices.
const HEARD: &str = "heard:";
/// Long enough for a second notice to come, were there one.
const SETTLE: Duration = Duration::from_millis(200);

/// The controls, by the id each has in the window.
const TABS: usize = 1;
const HELD: usize = 2;
const LIST: usize = 3;
const SEVERAL: usize = 4;
const QUIET: usize = 5;
const FIXED: usize = 6;
const FREE: usize = 7;
const VIEW: usize = 8;
const LABEL: usize = 9;
const TICKED: usize = 10;

/// From commctrl.h: what adds a tab and a row, and the flag that says the
/// text is given.
const TCM_INSERTITEMW: u32 = 0x133E;
const LVM_INSERTITEMW: u32 = 0x104D;
const WITH_TEXT: u32 = 1;
/// The style of a list view that shows its rows as a list.
const LVS_LIST: i32 = 3;
/// From commctrl.h: `TCN_SELCHANGING`, `TCN_SELCHANGE`, `LVN_ITEMCHANGED`.
const TAB_LEAVES: u32 = -552_i32 as u32;
const TAB_SHOWN: u32 = -551_i32 as u32;
const ROW_CHANGED: u32 = -101_i32 as u32;

/// `NMHDR` of winuser.h.
#[repr(C)]
struct Notice {
    from: HWND,
    id: usize,
    code: u32,
}

/// `TCITEMW` of commctrl.h.
#[repr(C)]
struct TabItem {
    mask: u32,
    states: [u32; 2],
    text: PCWSTR,
    length: i32,
    image: i32,
    data: LPARAM,
}

/// `LVITEMW` of commctrl.h.
#[repr(C)]
#[derive(Default)]
struct Row {
    mask: u32,
    item: i32,
    column: i32,
    states: [u32; 2],
    text: PCWSTR,
    length: i32,
    image: i32,
    data: LPARAM,
    rest: [usize; 5],
}

/// Adds `what` to the label of `window`.
fn note(window: HWND, what: &str) {
    let mut text = [0_u16; 512];
    // SAFETY: the calls take live handles of this thread and a string that
    // outlives them, and write only inside `text`.
    unsafe {
        let Ok(label) = GetDlgItem(Some(window), LABEL as i32) else {
            return;
        };
        let length = GetWindowTextW(label, &mut text) as usize;
        let before = String::from_utf16_lossy(&text[..length]);
        _ = SetWindowTextW(label, &HSTRING::from(format!("{before} {what}")));
    }
}

extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_COMMAND => note(window, &format!("{}={}", w.0 & 0xffff, w.0 >> 16)),
        WM_NOTIFY => {
            // SAFETY: Windows gives a pointer to this struct with the message.
            let notice = unsafe { &*(l.0 as *const Notice) };
            let what = match notice.code {
                TAB_LEAVES => "leaves",
                TAB_SHOWN => "shown",
                ROW_CHANGED => "changed",
                _ => return LRESULT(0),
            };
            note(window, &format!("{}={what}", notice.id));
            // This one says no.
            return LRESULT((notice.id == HELD && notice.code == TAB_LEAVES).into());
        }
        _ => {}
    }
    // SAFETY: the arguments are the ones Windows gave.
    unsafe { DefWindowProcW(window, message, w, l) }
}

/// Adds `text` to the control `to`, whose id is `id`.
fn add(to: HWND, id: usize, index: usize, text: &str) {
    let text = HSTRING::from(text);
    let tab = TabItem {
        mask: WITH_TEXT,
        states: [0; 2],
        text: PCWSTR(text.as_ptr()),
        length: 0,
        image: 0,
        data: LPARAM(0),
    };
    let row = Row {
        mask: WITH_TEXT,
        item: index as i32,
        text: PCWSTR(text.as_ptr()),
        ..Default::default()
    };
    let (message, item) = match id {
        TABS | HELD => (TCM_INSERTITEMW, (&raw const tab) as isize),
        VIEW => (LVM_INSERTITEMW, (&raw const row) as isize),
        FIXED | FREE => (CB_ADDSTRING, text.as_ptr() as isize),
        _ => (LB_ADDSTRING, text.as_ptr() as isize),
    };
    // SAFETY: the control is of this thread, and what `item` points to
    // outlives the call.
    unsafe { SendMessageW(to, message, Some(WPARAM(index)), Some(LPARAM(item))) };
}

/// Not a test: what the copy of this program runs. Alone it does nothing.
#[test]
#[ignore = "the stand-in the other test starts"]
fn stand_in_window() {
    let Ok(desktop) = std::env::var(DESKTOP) else {
        return;
    };
    let rights = DESKTOP_CREATEWINDOW.0
        | DESKTOP_READOBJECTS.0
        | DESKTOP_WRITEOBJECTS.0
        | DESKTOP_ENUMERATE.0;
    let name = HSTRING::from(desktop);
    // SAFETY: the name is a string that outlives the call.
    let desktop = unsafe { OpenDesktopW(&name, DESKTOP_CONTROL_FLAGS(0), false, rights) };
    let desktop = desktop.expect("the test's desktop opens");
    // Before any window: should this fail, none is made anywhere.
    // SAFETY: the handle is open, and this thread has no window or hook.
    unsafe { SetThreadDesktop(desktop) }.expect("this thread goes to it");
    // SAFETY: the class name and the procedure live as long as the process,
    // and every string is a literal or outlives its call.
    unsafe {
        LoadLibraryW(w!("comctl32.dll")).expect("Windows ships its controls");
        let instance = GetModuleHandleW(None).expect("this program's module");
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance.into(),
            lpszClassName: w!("OffhandControlsStandIn"),
            ..Default::default()
        };
        assert_ne!(RegisterClassW(&raw const class), 0);
        let make = |class, name, style: WINDOW_STYLE, at: [i32; 4], parent, id: usize| {
            let ([x, y, wide, high], id) = (at, (id != 0).then_some(HMENU(id as *mut _)));
            let (more, app) = (WINDOW_EX_STYLE(0), Some(instance.into()));
            CreateWindowExW(
                more, class, name, style, x, y, wide, high, parent, id, app, None,
            )
            .expect("the window is made")
        };
        let main = make(
            w!("OffhandControlsStandIn"),
            w!("stand-in"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            [40, 40, 400, 640],
            None,
            0,
        );
        let several = LBS_NOTIFY | LBS_EXTENDEDSEL;
        let ticked = LBS_NOTIFY | LBS_MULTIPLESEL;
        let controls: [(PCWSTR, i32, usize, &[&str]); 9] = [
            (w!("SysTabControl32"), 0, TABS, &["Letters", "Numbers"]),
            (w!("SysTabControl32"), 0, HELD, &["Draft", "Sent"]),
            (w!("LISTBOX"), LBS_NOTIFY, LIST, &["Apple", "Pear"]),
            (w!("LISTBOX"), several, SEVERAL, &["Ham", "Egg", "Jam"]),
            (w!("LISTBOX"), 0, QUIET, &["Hush", "Still"]),
            (
                w!("COMBOBOX"),
                CBS_DROPDOWNLIST,
                FIXED,
                &["Red", "REDDER", "Redder"],
            ),
            (w!("COMBOBOX"), CBS_DROPDOWN, FREE, &["Oak", "Elm"]),
            (w!("SysListView32"), LVS_LIST, VIEW, &["One", "Two"]),
            (w!("LISTBOX"), ticked, TICKED, &["Tea", "Milk"]),
        ];
        let child = WS_CHILD | WS_VISIBLE;
        for (y, (class, style, id, items)) in (0..).step_by(60).zip(controls) {
            let style = child | WINDOW_STYLE(style as u32);
            // The label names the combo box that follows it.
            let label = if id == FIXED { w!("Fixed") } else { w!("Free") };
            if id == FIXED || id == FREE {
                make(w!("STATIC"), label, child, [10, y, 60, 20], Some(main), 0);
            }
            let control = make(class, w!(""), style, [80, y, 200, 55], Some(main), id);
            for (index, item) in items.iter().enumerate() {
                add(control, id, index, item);
            }
        }
        let place = [10, 540, 360, 60];
        make(w!("STATIC"), w!("heard:"), child, place, Some(main), LABEL);
        let mut message = MSG::default();
        while GetMessageW(&raw mut message, None, 0, 0).0 > 0 {
            _ = TranslateMessage(&raw const message);
            DispatchMessageW(&raw const message);
        }
    }
}

/// The stand-in process, ended and its program file removed when dropped.
struct StandIn {
    process: Child,
    program: PathBuf,
}

impl StandIn {
    fn start(desktop: &str) -> Self {
        let this = std::env::current_exe().expect("this program has a path");
        let name = format!("offhand-controls-stand-in-{}.exe", std::process::id());
        let program = std::env::temp_dir().join(name);
        std::fs::copy(this, &program).expect("the program is copied");
        let process = Command::new(&program)
            .args(["--ignored", "--exact", "stand_in_window", "--nocapture"])
            .env(DESKTOP, desktop)
            .spawn()
            .expect("the copy starts");
        Self { process, program }
    }
}

impl Drop for StandIn {
    fn drop(&mut self) {
        _ = self.process.kill();
        _ = self.process.wait();
        _ = std::fs::remove_file(&self.program);
    }
}

/// Every notice the stand-in's window has had.
fn heard(platform: &mut WindowsPlatform, window: WindowHandle) -> String {
    let root = platform.snapshot(window).expect("the window is read");
    let label = all(&root).into_iter().find(|e| e.name.starts_with(HEARD));
    label.expect("the window has its label").name[HEARD.len()..].to_owned()
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn the_app_hears_of_each_choice_once() {
    use ElementAction::{Press, Select, SetValue};
    let front = in_front();
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(3))
        .expect("Windows makes a desktop and UI Automation starts");
    let desktop = platform.own_desktop().expect("it has one").to_owned();
    // Ended before the platform, whose desktop its window is on.
    let stand_in = StandIn::start(&desktop);
    let window = wait_for(|| {
        let windows = platform.windows().expect("the desktop's windows");
        let found = windows.into_iter().find(|w| w.title == "stand-in");
        found.map(|w| w.handle)
    });
    let window = window.expect("the stand-in shows its window");

    let set = |text: &str| SetValue(text.to_owned());
    let (tab, item, combo) = (Role::Tab, Role::ListItem, Role::ComboBox);
    // The action, what the app hears of it, and part of a refusal: SELCHANGE
    // (1), SELENDOK (9), EDITUPDATE (6), EDITCHANGE (5), and of a list that is
    // opened to look for a name DROPDOWN (7), SELENDCANCEL (10), CLOSEUP (8).
    let looked = " 6=7 6=10 6=8";
    let steps = [
        (tab, "Numbers", Press, " 1=leaves 1=shown", None),
        (tab, "Numbers", Press, "", None),
        (tab, "Letters", Select, " 1=leaves 1=shown", None),
        (tab, "Sent", Press, " 2=leaves", Some("did not leave")),
        (item, "Pear", Select, " 3=1", None),
        (item, "Pear", Press, "", None),
        (item, "Apple", Press, " 3=1", None),
        (item, "Egg", Select, " 4=1", None),
        (item, "Jam", Press, " 4=1", None),
        // A list that is made to say nothing says nothing.
        (item, "Still", Press, "", None),
        (combo, "Fixed", set("Redder"), " 6=9 6=1", None),
        (combo, "Fixed", set("Redder"), "", None),
        // The start of a name is no name.
        (combo, "Fixed", set("Re"), looked, Some("no option")),
        // Nor is one in another case, and the choice stays.
        (combo, "Fixed", set("redder"), looked, Some("no option")),
        (combo, "Free", set("Elm"), " 7=9 7=1", None),
        (combo, "Free", set("Ash"), " 7=6 7=5", None),
        // There it is a text like any other.
        (combo, "Free", set("elm"), " 7=6 7=5", None),
        // The field inside it, set by itself.
        (Role::TextField, "Free", set("Yew"), " 7=6 7=5", None),
        (item, "Two", Press, " 8=changed", None),
        (item, "Tea", Press, " 10=1", None),
        (item, "Milk", Press, " 10=1", None),
    ];
    for (role, name, action, wanted, refused) in steps {
        let step = format!("{action:?} on {role:?} {name:?}");
        let before = heard(&mut platform, window);
        let root = platform.snapshot(window).expect("the window is read");
        let element = find(&root, role, name).handle;
        let said = platform.act(element, &action).map_err(|e| e.message);
        sleep(SETTLE);
        let after = heard(&mut platform, window);
        let news = &after[before.len()..];
        println!("{step}: heard {news:?}, {said:?}");
        assert_eq!(news, wanted, "{step}");
        match refused {
            Some(why) => assert!(said.is_err_and(|said| said.contains(why)), "{step}"),
            None => assert_eq!(said, Ok(()), "{step}"),
        }
        let root = platform.snapshot(window).expect("the window is read");
        let now = find(&root, role, name);
        match action {
            SetValue(text) if refused.is_none() => assert_eq!(now.value, Some(text), "{step}"),
            SetValue(_) => assert_eq!(now.value.as_deref(), Some("Redder"), "{step}"),
            Press
            | Select
            | ElementAction::Focus
            | ElementAction::Scroll { .. }
            | ElementAction::Toggle
            | ElementAction::Expand
            | ElementAction::Collapse => {
                assert_eq!(now.state.selected, Some(refused.is_none()), "{step}");
            }
        }
    }

    // Each click there turned its own item on and left the other.
    let root = platform.snapshot(window).expect("the window is read");
    assert_eq!(find(&root, item, "Tea").state.selected, Some(true));

    // While a list is open the window is read whole, each option once.
    let fixed = find(&root, combo, "Fixed").handle;
    (platform.act(fixed, &ElementAction::Expand)).expect("the list opens");
    let root = platform.snapshot(window).expect("the window is read");
    assert_eq!(all(&root).iter().filter(|e| e.name == "Red").count(), 1);
    (platform.act(find(&root, item, "Red").handle, &Press)).expect("it is chosen");
    assert!(heard(&mut platform, window).ends_with(" 6=9 6=1"));

    let pid = stand_in.process.id();
    let now = in_front();
    assert_ne!(now.1, pid, "the stand-in came to the front");
    println!("front window unchanged: {}", now == front);
    drop(stand_in);
    drop(platform);
    assert!(wait_for(|| (!runs(pid)).then_some(())).is_some());
    assert!(wait_for(|| (!desktops().contains(&desktop)).then_some(())).is_some());
}
