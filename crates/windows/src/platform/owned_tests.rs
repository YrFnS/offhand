//! Which windows a window owns: the walk up its owners, the process that
//! made both, and what Windows itself says of two windows this test makes.
//! Those two are never shown, and nothing is asked of any other window.
//! And which of them has the keyboard, with one test on a desktop of its
//! own, ignored by default; run it by hand with
//! `cargo test -p offhand-windows --lib owned_tests -- --ignored --nocapture`.
//! Nothing of it comes onto the person's screen and nothing posts input.
//!
//! `Platform::keyboard_in` itself cannot be asked there: only the person's
//! desktop has a window in front, and the test holds that Windows names
//! none. What stands for it is the active window of the app's thread, which
//! is the window in front while the app is in front. The app's thread is
//! asked while it waits and takes no message, as one that hangs does.

use std::ffi::c_void;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::StationsAndDesktops::{
    DESKTOP_CONTROL_FLAGS, DESKTOP_CREATEMENU, DESKTOP_CREATEWINDOW, DESKTOP_READOBJECTS,
    DESKTOP_WRITEOBJECTS, OpenDesktopW, SetThreadDesktop,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CB_ADDSTRING, CB_GETDROPPEDSTATE, CB_SHOWDROPDOWN, CBS_DROPDOWNLIST,
    CreatePopupMenu, CreateWindowExW, DestroyWindow, GUI_POPUPMENUMODE, GUITHREADINFO,
    GetForegroundWindow, GetGUIThreadInfo, GetWindowThreadProcessId, MF_STRING, PostMessageW,
    SendMessageW, TPM_LEFTALIGN, TrackPopupMenu, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CANCELMODE,
    WS_CAPTION, WS_CHILD, WS_EX_TOOLWINDOW, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
};
use windows::core::{HSTRING, PCWSTR, w};

use super::owned::{above, has_keyboard, leads, owns, same_maker};
use crate::listed::{Owner, Seen};
use crate::own_desktop::OwnDesktop;

/// A handle with this number. No call is made with it.
fn window(number: usize) -> HWND {
    HWND(number as *mut c_void)
}

/// Who owns whom in these tests: 2 and 3 are a menu and a dialog of 1, 4
/// is a dialog of 3, 5 is a window of its own, 6 a dialog of 5, and 8 and
/// 9 own each other.
fn owner_of(of: HWND) -> HWND {
    let owner = match of.0 as usize {
        2 | 3 => 1,
        4 => 3,
        6 => 5,
        8 => 9,
        9 => 8,
        _ => 0,
    };
    window(owner)
}

#[test]
fn a_window_is_owned_when_its_owners_lead_to_the_listed_window() {
    let session = window(1);
    for owned in [2, 3, 4] {
        assert!(leads(window(owned), session, owner_of), "{owned}");
    }
    // Itself, a window of its own, another window's dialog, no window.
    for other in [1, 5, 6, 0, 7] {
        assert!(!leads(window(other), session, owner_of), "{other}");
    }
    // Owning is one way: a dialog does not own the window behind it.
    assert!(!leads(session, window(3), owner_of));
    assert!(!leads(window(3), window(4), owner_of));
}

#[test]
fn the_walk_up_the_owners_ends() {
    // Two windows that own each other lead to no third.
    assert!(!leads(window(8), window(1), owner_of));
    // And a chain longer than the walk goes is not followed to its end.
    let below = |of: HWND| window((of.0 as usize).saturating_sub(1));
    assert!(leads(window(9), window(1), below));
    assert!(!leads(window(10), window(1), below));
}

#[test]
fn the_keyboard_is_in_the_dialog_in_front_and_else_in_the_window() {
    let session = window(1);
    let told = |front| has_keyboard(session, window(front), owner_of);
    // Its dialogs, and a dialog of one of them.
    for dialog in [2, 3, 4] {
        assert_eq!(told(dialog), window(dialog), "{dialog}");
    }
    // Itself, no window in front, a window of its own and its dialog, and
    // two that own each other.
    for other in [1, 0, 5, 6, 8] {
        assert_eq!(told(other), session, "{other}");
    }
}

#[test]
fn only_a_window_of_the_same_process_is_owned() {
    let app = Owner {
        process: 4120,
        started: 133_800_000_000_000_000,
    };
    let other = Owner {
        process: 9044,
        ..app
    };
    // A later process that Windows gave the id of the first to.
    let later = Owner {
        started: app.started + 1,
        ..app
    };
    assert!(same_maker(Seen::Owned(app), Seen::Owned(app)));
    for theirs in [
        Seen::Owned(other),
        Seen::Owned(later),
        Seen::Gone,
        Seen::Unopened,
    ] {
        assert!(!same_maker(theirs, Seen::Owned(app)), "{theirs:?}");
        assert!(!same_maker(Seen::Owned(app), theirs), "{theirs:?}");
    }
    // Two windows Windows names no process for are not known to be one's.
    assert!(!same_maker(Seen::Unopened, Seen::Unopened));
    assert!(!same_maker(Seen::Gone, Seen::Gone));
}

/// A window of this process that is never shown, owned by `owner`.
fn hidden(owner: Option<HWND>) -> HWND {
    // SAFETY: the class is one Windows registers for every process, the
    // title is a static string, and no pointer outlives the call.
    let made = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!("offhand test"),
            WS_POPUP,
            0,
            0,
            10,
            10,
            owner,
            None,
            None,
            None,
        )
    };
    made.expect("Windows makes a window that is not shown")
}

#[test]
fn windows_says_who_owns_a_window_and_a_hidden_one_is_not_owned() {
    let main = hidden(None);
    let dialog = hidden(Some(main));
    let nested = hidden(Some(dialog));
    let apart = hidden(None);

    assert_eq!(above(dialog), main);
    assert!(above(main).is_invalid());
    assert!(leads(dialog, main, above));
    assert!(leads(nested, main, above));
    assert!(!leads(apart, main, above));
    assert!(!leads(main, dialog, above));
    // The whole rule: none of them shows, so none is owned.
    assert!(!owns(main, dialog));
    assert!(!owns(main, apart));
    assert!(!owns(main, main));

    // SAFETY: each is a window this thread made, destroyed once. An owner
    // takes the windows it owns with it.
    unsafe {
        DestroyWindow(nested).expect("the window is this thread's");
        assert!(above(nested).is_invalid());
        DestroyWindow(main).expect("the window is this thread's");
        DestroyWindow(apart).expect("the window is this thread's");
    }
    // A handle that names no window any more has no owner.
    assert!(above(dialog).is_invalid());
    assert!(!leads(dialog, main, above));
    assert!(!owns(main, dialog));
}

/// A window that shows, of a class of the system's.
fn make(class: PCWSTR, style: WINDOW_STYLE, more: WINDOW_EX_STYLE, of: Option<HWND>) -> HWND {
    let (style, name) = (style | WS_VISIBLE, w!("offhand test"));
    // SAFETY: the class and the name are static strings, `of` is a window
    // of this thread, and no pointer outlives the call.
    let made = unsafe {
        CreateWindowExW(
            more, class, name, style, 10, 10, 200, 200, of, None, None, None,
        )
    };
    made.expect("Windows makes the window")
}

/// The probe of issue #211, not for merging: a step of this test on stderr,
/// which nothing buffers, with the seconds since the first.
fn step(what: &str) {
    static BEGAN: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let at = BEGAN.get_or_init(Instant::now).elapsed().as_secs_f64();
    eprintln!("STEP {at:8.3}s {what}");
}

/// The app's thread: at each stop it says what is open and which window
/// should have the keyboard, and waits. The window itself comes first.
fn app(says: &mpsc::Sender<(&'static str, isize)>, waits: &mpsc::Receiver<()>) {
    let stop = |open, window: HWND| {
        step(&format!("the app has {open} and says so"));
        says.send((open, window.0 as isize)).expect("it listens");
        waits.recv().expect("the test goes on");
        step(&format!("the app goes on after {open}"));
    };
    let plain = WINDOW_EX_STYLE(0);
    step("the app makes its window");
    let main = make(w!("STATIC"), WS_OVERLAPPEDWINDOW, plain, None);
    step("the app makes the field");
    let field = make(w!("EDIT"), WS_CHILD, plain, Some(main));
    let list = WS_CHILD | WINDOW_STYLE(CBS_DROPDOWNLIST as u32);
    step("the app makes the list");
    let list = make(w!("COMBOBOX"), list, plain, Some(main));
    // SAFETY: every window and the menu are this thread's, the strings are
    // static, and each call takes its arguments by value.
    unsafe {
        step("the app gives the field the focus");
        let had = SetFocus(Some(field));
        step(&format!("the focus was in {had:?}"));
        had.expect("the field takes the focus");
        stop("a field that has the focus", main);

        let send = |message, w, l| SendMessageW(list, message, Some(WPARAM(w)), Some(LPARAM(l)));
        send(CB_ADDSTRING, 0, w!("Apples").0 as isize);
        step("the app opens the list");
        send(CB_SHOWDROPDOWN, 1, 0);
        assert_eq!(send(CB_GETDROPPEDSTATE, 0, 0).0, 1, "the list is open");
        stop("a drop-down list", main);
        send(CB_SHOWDROPDOWN, 0, 0);

        let menu = CreatePopupMenu().expect("a menu is made");
        AppendMenuW(menu, MF_STRING, 1, w!("Apples")).expect("it has an item");
        step("the app says it opens a menu, and opens it");
        says.send(("a menu", main.0 as isize)).expect("it listens");
        // It returns once the test has closed the menu.
        _ = TrackPopupMenu(menu, TPM_LEFTALIGN, 20, 20, None, main, None);
        step("the menu has closed");
        waits.recv().expect("the test goes on");

        // As a modal dialog does, with a control named as its owner.
        _ = EnableWindow(main, false);
        let titled = WS_POPUP | WS_CAPTION;
        let dialog = make(w!("STATIC"), titled, plain, Some(field));
        stop("a modal dialog", dialog);
        let nested = make(w!("STATIC"), titled, plain, Some(dialog));
        stop("a dialog of the dialog", nested);
        DestroyWindow(nested).expect("it closes");
        _ = EnableWindow(main, true);
        DestroyWindow(dialog).expect("it closes");
        stop("nothing, with the dialogs closed", main);

        let tool = make(w!("STATIC"), titled, WS_EX_TOOLWINDOW, Some(main));
        stop("a tool window", tool);
        let apart = make(w!("STATIC"), WS_OVERLAPPEDWINDOW, plain, None);
        stop("a window of the app's that none owns", main);
        DestroyWindow(apart).expect("it closes");
        DestroyWindow(main).expect("it closes");
    }
}

/// What Windows says of the thread that made `window`.
fn info(window: HWND) -> GUITHREADINFO {
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: the pointer is to `info`, which says its own size.
    unsafe {
        let thread = GetWindowThreadProcessId(window, None);
        GetGUIThreadInfo(thread, &raw mut info).expect("Windows knows the thread");
    }
    info
}

#[test]
#[ignore = "makes a desktop of its own and windows on it"]
fn a_dialog_and_a_tool_window_take_the_keyboard_and_a_menu_and_a_list_do_not() {
    step("the test makes a desktop");
    let desktop = OwnDesktop::make().expect("a desktop is made");
    step(&format!("the desktop is {}", desktop.name()));
    let name = HSTRING::from(desktop.name());
    let (says, said) = mpsc::channel();
    let (go, waits) = mpsc::channel();
    let thread = std::thread::spawn(move || {
        // To make a window and a menu there, and to be sent messages.
        let rights = DESKTOP_CREATEWINDOW.0
            | DESKTOP_CREATEMENU.0
            | DESKTOP_READOBJECTS.0
            | DESKTOP_WRITEOBJECTS.0;
        // SAFETY: the name outlives the call, and the thread joins the
        // test's desktop before it has a window.
        unsafe {
            let desktop = OpenDesktopW(&name, DESKTOP_CONTROL_FLAGS(0), false, rights);
            step(&format!("the app's thread opens the desktop: {desktop:?}"));
            SetThreadDesktop(desktop.expect("it opens")).expect("the thread joins it");
        }
        step("the app's thread is on the desktop");
        app(&says, &waits);
        step("the app's thread ends");
    });
    let wait = Duration::from_secs(10);
    let handle = |window: isize| HWND(window as *mut std::ffi::c_void);
    let mut main = None;
    loop {
        let (open, wanted) = match said.recv_timeout(wait) {
            Ok(told) => told,
            Err(why) => {
                step(&format!("the test hears no more of the app: {why:?}"));
                break;
            }
        };
        step(&format!("the test heard of {open}"));
        let main = *main.get_or_insert(handle(wanted));
        let in_a_menu = || info(main).flags.contains(GUI_POPUPMENUMODE);
        let until = Instant::now() + wait;
        while open == "a menu" && !in_a_menu() {
            assert!(Instant::now() < until, "the menu does not open");
            std::thread::sleep(Duration::from_millis(10));
        }
        let asked = Instant::now();
        let (active, focus) = (info(main).hwndActive, info(main).hwndFocus);
        step(&format!(
            "active {active:?}, focus {focus:?}: which has the keyboard?"
        ));
        let told = has_keyboard(main, active, above);
        let took = asked.elapsed();
        println!("RAN: {open}: active {active:?}, focus {focus:?}, told {told:?}, in {took:?}");
        assert_eq!(told, handle(wanted), "{open}");
        // SAFETY: the call takes no argument.
        let front = unsafe { GetForegroundWindow() };
        assert!(front.is_invalid(), "{front:?} is in front there");
        if open == "a menu" {
            // SAFETY: the call takes its arguments by value.
            unsafe { PostMessageW(Some(main), WM_CANCELMODE, WPARAM(0), LPARAM(0)) }
                .expect("the menu is closed");
        }
        go.send(()).expect("the thread waits");
    }
    step("the test waits for the app's thread to end");
    thread.join().expect("every window opened and closed");
    step("the app's thread has ended");
}
