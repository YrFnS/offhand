//! A stand-in whose window, or a window inside it that another thread of
//! it made, takes no message until its test wakes it, on a desktop of
//! offhand's own (`own_stand_in`). Both windows have the same four
//! controls: a button that puts their thread to sleep, a button and a text
//! field with no name, and a mark that reads "idle" until that button is
//! pressed. The window inside is titled "inner". Nothing comes onto the
//! person's screen.

use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, Platform, RawElement};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, FindWindowExW, GUITHREADINFO, GetDlgItem,
    GetGUIThreadInfo, GetMessageW, GetWindowThreadProcessId, HMENU, IsChild, IsHungAppWindow, MSG,
    RegisterClassW, SetWindowTextW, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_COMMAND,
    WM_LBUTTONUP, WNDCLASSW, WS_CHILD, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};
use windows::core::{PCWSTR, w};

use crate::own_desk::{all, wait_for};
use crate::own_stand_in::{Desk, REQUEST, joins, sleeps};

/// How long a thread of the stand-in sleeps when no test wakes it: far
/// longer than Windows waits before it calls a window hung.
const ASLEEP: Duration = Duration::from_secs(30);
const CLASS: PCWSTR = w!("OffhandHungStandIn");
const SLEEP: usize = 1;
const NO_NAME: usize = 2;
const MARK: usize = 4;

/// Of both windows: the first button keeps the thread, the one with no name
/// writes that it was pressed, and so does a mouse button that comes up.
extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let mark = |text| {
        // SAFETY: the window is this thread's, and the text is a literal.
        unsafe {
            let mark = GetDlgItem(Some(window), MARK as i32).expect("the window has a mark");
            SetWindowTextW(mark, text).expect("the mark takes a text");
        }
    };
    // A click of a button comes with its number alone.
    match (message, w.0) {
        (WM_COMMAND, SLEEP) => sleeps(ASLEEP),
        (WM_COMMAND, NO_NAME) => mark(w!("pressed")),
        (WM_LBUTTONUP, _) => mark(w!("up")),
        _ => {}
    }
    // SAFETY: the arguments are the ones Windows gave.
    unsafe { DefWindowProcW(window, message, w, l) }
}

/// Makes a window of the stand-in's class with its four controls, and takes
/// its messages for as long as the program runs.
fn window(title: PCWSTR, sleep: PCWSTR, style: WINDOW_STYLE, at: [i32; 4], parent: Option<HWND>) {
    // SAFETY: the class is registered, and every string is a literal.
    unsafe {
        let instance = GetModuleHandleW(None).expect("this program's module");
        let make = |class, name, style, at: [i32; 4], parent, id: usize| {
            let [x, y, wide, high] = at;
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class,
                name,
                style,
                x,
                y,
                wide,
                high,
                parent,
                (id != 0).then_some(HMENU(id as *mut _)),
                Some(instance.into()),
                None,
            )
            .expect("the window is made")
        };
        let main = make(CLASS, title, style | WS_VISIBLE, at, parent, 0);
        let controls = [
            (w!("BUTTON"), sleep, SLEEP),
            // Neither has a text, nor a label before it: no name.
            (w!("BUTTON"), w!(""), NO_NAME),
            (w!("EDIT"), w!(""), 3),
            // After them, so that it names none.
            (w!("STATIC"), w!("idle"), MARK),
        ];
        for (y, (class, name, id)) in (0..).step_by(35).zip(controls) {
            let at = [10, 10 + y, 150, 30];
            make(class, name, WS_CHILD | WS_VISIBLE, at, Some(main), id);
        }
        if parent.is_none() {
            // The window inside is another thread's, so it can hang alone.
            let outer = main.0 as isize;
            std::thread::spawn(move || {
                assert!(joins(), "the thread goes to the test's desktop");
                let (outer, at) = (HWND(outer as *mut _), [180, 10, 180, 160]);
                window(w!("inner"), w!("Inner sleep"), WS_CHILD, at, Some(outer));
            });
        }
        let mut message = MSG::default();
        while GetMessageW(&raw mut message, None, 0, 0).0 > 0 {
            _ = TranslateMessage(&raw const message);
            DispatchMessageW(&raw const message);
        }
    }
}

/// What the copy of the test program runs. Alone it does nothing.
pub fn stand_in() {
    if !joins() {
        return;
    }
    // SAFETY: the class name and the procedure live as long as the process.
    unsafe {
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: GetModuleHandleW(None)
                .expect("this program's module")
                .into(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        assert_ne!(RegisterClassW(&raw const class), 0);
    }
    let at = [40, 40, 400, 380];
    window(w!("stand-in"), w!("Sleep"), WS_OVERLAPPEDWINDOW, at, None);
}

/// The stand-in on its desk, and what its window read before it slept.
pub struct Sleeper {
    pub desk: Desk,
    pub root: RawElement,
}

impl Sleeper {
    /// The stand-in with both its windows read, and awake.
    pub fn new() -> Self {
        let mut desk = Desk::new();
        let read = wait_for(|| {
            let root = desk.platform.snapshot(desk.window).ok()?;
            let both = all(&root).iter().any(|now| now.name == "Inner sleep");
            both.then_some(root)
        });
        let root = read.expect("the window and the one inside it are read");
        Self { desk, root }
    }

    /// Puts the thread of the stand-in's window to sleep, or with `inner`
    /// that of the window inside it. With `hung` it returns once Windows
    /// calls that window hung, and else at once: the app is only busy.
    pub fn sleep(mut self, inner: bool, hung: bool) -> Self {
        let name = if inner { "Inner sleep" } else { "Sleep" };
        let button = self.part(inner, Role::Button, name).handle;
        let pressed = self.desk.platform.act(button, &ElementAction::Press);
        assert_eq!(pressed, Ok(()));
        let slept = Instant::now();
        let top = HWND(self.desk.window.0 as *mut _);
        // SAFETY: the strings are literals, and each call takes the handles
        // by value, whatever they name.
        let is_hung = |inside: bool| unsafe {
            let inside = inside.then(|| FindWindowExW(Some(top), None, CLASS, w!("inner")));
            let asked = inside.map_or(Some(top), Result::ok);
            IsHungAppWindow(asked.expect("the window inside is there")).as_bool()
        };
        if hung {
            wait_for(|| is_hung(inner).then_some(())).expect("Windows calls the window hung");
            println!("RAN: Windows called it hung after {:?}", slept.elapsed());
            // The window outside is another thread's, which is awake.
            assert_eq!(is_hung(false), !inner);
        }
        self
    }

    /// The element of that role and name as the window read last: with
    /// `inner` the one in the window inside, and else the one outside it.
    pub fn part(&self, inner: bool, role: Role, name: &str) -> RawElement {
        let found = self.found(inner, role, name);
        found.unwrap_or_else(|| panic!("the stand-in has a {role:?} named {name:?}"))
    }

    fn found(&self, inner: bool, role: Role, name: &str) -> Option<RawElement> {
        let inside = all(&self.root)
            .into_iter()
            .find(|now| now.name == "inner")?;
        let inside = all(inside);
        let is = |now: &&RawElement| {
            let within = inside.iter().any(|part| std::ptr::eq(*part, *now));
            now.role == role && now.name == name && within == inner
        };
        all(&self.root).into_iter().find(is).cloned()
    }

    /// Wakes the stand-in, and gives what its window reads once it has taken
    /// the messages that waited for it. The desk ends here.
    pub fn woken(mut self) -> Self {
        self.desk.wake();
        let mut read = || wait_for(|| self.desk.platform.snapshot(self.desk.window).ok());
        read().expect("the app takes messages again");
        std::thread::sleep(Duration::from_millis(300));
        self.root = read().expect("the app still takes messages");
        self
    }

    /// What the mark reads and what the field with no name holds, of the
    /// window inside with `inner`.
    pub fn mark(&self, inner: bool) -> (String, Option<String>) {
        let read = |name: &&str| self.found(inner, Role::Text, name);
        let found = ["idle", "pressed", "up"].iter().find_map(read);
        let mark = found.expect("the window has a mark").name;
        let field = self.found(inner, Role::TextField, "");
        let holds = field.and_then(|field| field.value);
        println!("RAN: awake again, the mark reads {mark:?} and the field holds {holds:?}");
        (mark, holds)
    }

    /// Whether Windows says that the keyboard is in a hung window inside the
    /// stand-in's, which it says without the app. A button that is pressed
    /// takes the keyboard, where its app's thread has one to give.
    pub fn keyboard_in_a_hung_window_inside(&self) -> bool {
        let top = HWND(self.desk.window.0 as *mut _);
        let mut thread = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: the pointer is to a local the call fills, and every other
        // argument is a value, whatever the handles name.
        unsafe {
            let made = GetWindowThreadProcessId(top, None);
            GetGUIThreadInfo(made, &raw mut thread).is_ok()
                && IsChild(top, thread.hwndFocus).as_bool()
                && IsHungAppWindow(thread.hwndFocus).as_bool()
        }
    }
}

/// What `ask` says, and how long it took, printed under `what`.
pub fn timed<T: std::fmt::Debug>(
    what: &str,
    ask: impl FnOnce() -> Result<T, Error>,
) -> (Duration, Result<T, Error>) {
    let started = Instant::now();
    let said = ask();
    let took = started.elapsed();
    println!("RAN: {what}: {took:?}, {said:?}");
    (took, said)
}

/// Holds that `said` is that Windows calls the window hung, or with `inner`
/// a window inside it, and that nothing was sent: at once, with no word of
/// a time or of having been done.
pub fn refused<T: std::fmt::Debug>(inner: bool, (took, said): (Duration, Result<T, Error>)) {
    let said = said.expect_err("nothing is asked of a hung window");
    assert_eq!(said.code, ErrorCode::Io, "{said:?}");
    let which = if inner {
        "a window inside the window is"
    } else {
        "the window is"
    };
    assert!(said.message.starts_with(which), "{said:?}");
    assert!(said.message.contains("calls it hung"), "{said:?}");
    assert!(said.message.contains("nothing was sent"), "{said:?}");
    assert!(!said.message.contains("in time"), "{said:?}");
    assert!(!said.message.contains("may have been done"), "{said:?}");
    assert!(took < REQUEST / 2, "{took:?}");
}
