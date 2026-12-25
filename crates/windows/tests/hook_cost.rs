//! How long the person's own input waits for offhand while a drive batch
//! runs, and whether raw input would tell offhand's events from theirs.
//! Ignored by default; run by hand, with the mouse and the keyboard left
//! alone meanwhile:
//! `cargo test -p offhand-windows --test hook_cost -- --ignored --nocapture`.
//!
//! The events are posted by this test without offhand's mark, so the hooks
//! take each for the person's. Windows calls the hooks for a posted event
//! before the call that posts it returns, as it does for a device's before an
//! app gets it. So the call with the hooks set, less the call without them, is
//! what they add. The events are the release of F24, a key that is not down,
//! and the pointer a few pixels aside and back.

#![cfg(windows)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::thread::{available_parallelism, scope, sleep, spawn};
use std::time::{Duration, Instant};

use offhand_core::platform::{PersonWatch, Platform};
use offhand_windows::WindowsPlatform;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP, MOUSEEVENTF_MOVE,
    MOUSEINPUT, SendInput, VK_F24,
};
use windows::Win32::UI::Input::{
    GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RID_INPUT,
    RIDEV_INPUTSINK, RIM_TYPEKEYBOARD, RIM_TYPEMOUSE, RegisterRawInputDevices,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GetCursorPos, GetMessageW, HWND_MESSAGE, MSG, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_INPUT,
};
use windows::core::w;

/// How many events each kind is measured with, and how many moves are
/// followed until the pointer is where they put it.
const EVENTS: usize = 2000;
const FOLLOWED: usize = 100;
/// What offhand's own events carry (`person::MARK`), and a mark of another
/// program's.
const MARK: usize = 0x4F46_4648;
const OTHER: usize = 0x1234;

fn key(mark: usize) -> INPUT {
    let ki = KEYBDINPUT {
        wVk: VK_F24,
        dwFlags: KEYEVENTF_KEYUP,
        dwExtraInfo: mark,
        ..Default::default()
    };
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki },
    }
}

fn moved(dx: i32, mark: usize) -> INPUT {
    let mi = MOUSEINPUT {
        dx,
        dwFlags: MOUSEEVENTF_MOVE,
        dwExtraInfo: mark,
        ..Default::default()
    };
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi },
    }
}

fn post(event: INPUT) {
    // SAFETY: the slice holds one whole `INPUT`, whose type matches the union
    // field it filled, and the size is that of one.
    let taken = unsafe { SendInput(&[event], size_of::<INPUT>() as i32) };
    assert_eq!(taken, 1, "Windows takes the event");
}

fn pointer() -> (i32, i32) {
    let mut at = POINT::default();
    // SAFETY: the pointer is to a local, which the call fills.
    unsafe { GetCursorPos(&raw mut at) }.expect("Windows says where the pointer is");
    (at.x, at.y)
}

/// Some pixels to the right, and back at every other move. Windows can round
/// a move of one away.
const fn aside(at: usize) -> i32 {
    if at.is_multiple_of(2) { 10 } else { -10 }
}

/// Prints how long the events took that `took` holds, and gives the median.
fn told_of(what: &str, mut took: Vec<Duration>) -> Duration {
    took.sort();
    let last = took.len() - 1;
    let at = |share: usize| took[last * share / 1000].as_secs_f64() * 1e6;
    println!(
        "RAN: {what}: median {:.0} us, 99 of 100 within {:.0} us, 999 of 1000 within {:.0} us, \
         longest {:.0} us",
        at(500),
        at(990),
        at(999),
        at(1000)
    );
    took[last / 2]
}

/// Posts the events, and prints what the calls took and how long the pointer
/// takes to arrive. Gives the medians of a key and of a move.
fn measured(what: &str) -> [Duration; 2] {
    let timed = |event| {
        let began = Instant::now();
        post(event);
        began.elapsed()
    };
    let took = |event: fn(usize) -> INPUT| (0..EVENTS).map(|at| timed(event(at))).collect();
    let medians = [
        told_of(&format!("{what}, key"), took(|_| key(0))),
        told_of(&format!("{what}, move"), took(|at| moved(aside(at), 0))),
    ];
    // Every move before has arrived by then.
    sleep(Duration::from_millis(500));
    let arrives = |at| {
        let (before, began) = (pointer(), Instant::now());
        post(moved(aside(at), 0));
        while pointer() == before && began.elapsed() < Duration::from_millis(200) {
            std::hint::spin_loop();
        }
        began.elapsed()
    };
    let arrived = (0..FOLLOWED).map(arrives).collect();
    told_of(&format!("{what}, pointer there"), arrived);
    medians
}

/// `measured` while every processor has twice as much to do as it can.
fn busy(what: &str) {
    let done = AtomicBool::new(false);
    let threads = 2 * available_parallelism().map_or(4, usize::from);
    scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while !done.load(Ordering::Relaxed) {
                    std::hint::spin_loop();
                }
            });
        }
        measured(what);
        done.store(true, Ordering::Relaxed);
    });
}

/// One event as raw input tells it.
struct Raw {
    at: Instant,
    kind: u32,
    /// The device it came from, which a posted event has none of.
    device: bool,
    extra: u32,
}

/// Registers this process for raw input of every window's keys and pointer,
/// on a thread of its own, and hands on what it is told.
fn raw_input() -> Receiver<Raw> {
    let (tell, told) = channel();
    let (ready, begun) = channel();
    spawn(move || {
        // SAFETY: the class is one of the system's own and the window shows
        // nothing. The devices are named in the structure the call takes, whose
        // size is given, and their events go to that window, this thread's.
        let window = unsafe {
            let window = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!(""),
                WINDOW_STYLE::default(),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
            .expect("Windows makes a window for messages");
            // The generic desktop page: 6 is a keyboard, 2 a mouse.
            let devices = [6, 2].map(|usage| RAWINPUTDEVICE {
                usUsagePage: 1,
                usUsage: usage,
                dwFlags: RIDEV_INPUTSINK,
                hwndTarget: window,
            });
            RegisterRawInputDevices(&devices, size_of::<RAWINPUTDEVICE>() as u32)
                .expect("Windows gives raw input");
            window
        };
        ready.send(()).expect("the test waits");
        let mut message = MSG::default();
        // SAFETY: the pointer is to `message`, which the call fills.
        while unsafe { GetMessageW(&raw mut message, None::<HWND>, 0, 0) }.0 > 0 {
            if message.message != WM_INPUT || message.hwnd != window {
                continue;
            }
            let at = Instant::now();
            let mut raw = RAWINPUT::default();
            let mut size = size_of::<RAWINPUT>() as u32;
            // SAFETY: the handle is that of the message just taken; `raw` has
            // the room `size` says, which holds a key's or a mouse's event.
            let read = unsafe {
                GetRawInputData(
                    HRAWINPUT(message.lParam.0 as *mut _),
                    RID_INPUT,
                    Some((&raw mut raw).cast()),
                    &raw mut size,
                    size_of::<RAWINPUTHEADER>() as u32,
                )
            };
            assert!(read > 0 && read != u32::MAX, "the event is read");
            let kind = raw.header.dwType;
            // SAFETY: the kind says which field of the union the call filled.
            let extra = unsafe {
                if kind == RIM_TYPEKEYBOARD.0 {
                    raw.data.keyboard.ExtraInformation
                } else {
                    raw.data.mouse.ulExtraInformation
                }
            };
            let device = !raw.header.hDevice.is_invalid();
            let raw = Raw {
                at,
                kind,
                device,
                extra,
            };
            if tell.send(raw).is_err() {
                return;
            }
        }
    });
    begun.recv().expect("raw input is asked for");
    told
}

/// Whether raw input says of each event whose it is, and how late.
fn tells(told: &Receiver<Raw>) {
    for (what, mark) in [("offhand's own", MARK), ("another program's", OTHER)] {
        for (kind, name) in [(RIM_TYPEKEYBOARD.0, "key"), (RIM_TYPEMOUSE.0, "move")] {
            let (mut late, mut marked, mut device) = (Vec::new(), 0, 0);
            for at in 0..200 {
                while told.try_recv().is_ok() {}
                let began = Instant::now();
                post(if name == "key" {
                    key(mark)
                } else {
                    moved(aside(at), mark)
                });
                let Ok(raw) = told.recv_timeout(Duration::from_millis(500)) else {
                    continue;
                };
                assert_eq!(raw.kind, kind, "{name}");
                late.push(raw.at.duration_since(began));
                marked += usize::from(raw.extra as usize == mark);
                device += usize::from(raw.device);
            }
            late.sort();
            println!(
                "RAN: raw input of {what} {name}: {} of 200 told, {marked} with the mark, {device} \
                 with a device; median {:?} after the post, latest {:?}",
                late.len(),
                late.get(late.len() / 2),
                late.last()
            );
        }
    }
}

#[test]
#[ignore = "posts keys and moves that do nothing on the real desktop"]
fn what_the_hooks_add_to_each_event_of_the_person() {
    let mut platform =
        WindowsPlatform::new(Duration::from_secs(5)).expect("UI Automation starts on a desktop");
    let bare = measured("no hooks");
    busy("no hooks, all processors busy");
    let start = PersonWatch::Start { moves: true };
    platform.person_input(start).expect("the hooks are set");
    let hooked = measured("offhand's hooks");
    busy("offhand's hooks, all processors busy");
    let seen = platform.person_input(PersonWatch::Look);
    let seen = seen.expect("the watch answers").expect("a watch runs");
    assert!(
        seen.latest.is_some(),
        "the hooks took them for the person's"
    );
    let ended = platform.person_input(PersonWatch::End);
    ended.expect("the watch ends");
    let again = measured("no hooks again");

    let told = raw_input();
    let raw = measured("raw input");
    busy("raw input, all processors busy");
    tells(&told);
    println!(
        "RAN: medians of a key and a move: no hooks {bare:?} and {again:?}, hooks {hooked:?}, raw input {raw:?}"
    );
    // A mouse tells of itself every 1 to 8 ms, and a display shows a picture
    // every 4 to 17.
    for (hooked, bare) in hooked.into_iter().zip(bare) {
        let added = hooked.saturating_sub(bare);
        assert!(added < Duration::from_millis(1), "the hooks add {added:?}");
    }
}
