//! What there is of a drawing while offhand asks the person a question, and
//! where the text of an agent on a desktop of its own is drawn. Ignored by
//! default; run by hand with
//! `cargo test -p offhand-windows --lib drawn::asked_tests -- --ignored --nocapture`.
//!
//! Nothing here posts input. Each question closes by itself after a few
//! seconds. One test starts this program again, as an offhand of its own that
//! draws and whose thread is then stopped. What a run found of the question itself is told in a line that
//! begins `RAN`, and where the text of an agent on its own desktop landed in
//! one that begins `RAN` or, where a first run finds it elsewhere, `NOT
//! VERIFIED`.

use std::ffi::c_void;
use std::process::{Command, Stdio};
use std::sync::PoisonError;
use std::thread::{sleep, spawn};
use std::time::{Duration, Instant};

use offhand_core::modes::Mode;
use offhand_core::perception::Bounds;
use offhand_core::platform::{Colour, Drawing, Form, Platform, frame};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::System::Threading::{
    OpenThread, ResumeThread, SuspendThread, THREAD_SUSPEND_RESUME,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, GA_ROOT, GWL_EXSTYLE, GetAncestor, GetForegroundWindow,
    GetLayeredWindowAttributes, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId,
    WS_EX_TOPMOST, WindowFromPoint,
};
use windows::core::{Owned, PCWSTR, w};

use super::Drawn;
use super::agent_tests::{
    FILLED, agents_drawing, came, drawing_window, of_the_drawing, said, shows,
};
use super::live_tests::{AROUND, TURN};
use crate::WindowsPlatform;
use crate::own_desktop_tests::{ALONE, desktop_of, this_thread};

/// The question of offhand, once one shows within five seconds.
fn question_window() -> Option<HWND> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        // SAFETY: both strings are constants that end in a zero.
        match unsafe { FindWindowW(w!("offhand question"), w!("offhand")) } {
            Ok(found) => return Some(found),
            Err(_) if Instant::now() > deadline => return None,
            Err(_) => sleep(Duration::from_millis(20)),
        }
    }
}

/// What a second thread saw while the question showed: no drawing; the
/// question shown and marked as above the others; the window at its middle is
/// the question; the whole of it is on a display; and it is not in front.
type Looked = Option<[bool; 5]>;

fn looks_at_the_question() -> Looked {
    let question = question_window()?;
    sleep(Duration::from_millis(300));
    let mut place = RECT::default();
    let displays = crate::capture::displays().unwrap_or_default();
    // SAFETY: each call takes the handle by value and only looks, and the
    // pointer is to `place`, which its call fills.
    unsafe {
        _ = GetWindowRect(question, &raw mut place);
        let middle = POINT {
            x: (place.left + place.right) / 2,
            y: (place.top + place.bottom) / 2,
        };
        let style = GetWindowLongW(question, GWL_EXSTYLE) as u32;
        let on = |display: &Bounds| {
            display.holds(place.left, place.top) && display.holds(place.right - 1, place.bottom - 1)
        };
        Some([
            drawing_window().is_none(),
            shows(question) && style & WS_EX_TOPMOST.0 != 0,
            GetAncestor(WindowFromPoint(middle), GA_ROOT) == question,
            displays.iter().any(on),
            GetForegroundWindow() != question,
        ])
    }
}

#[test]
#[ignore = "draws on the real desktop and asks a question that closes itself after two seconds"]
fn nothing_is_drawn_while_a_question_shows_and_the_drawing_is_back_after_it() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    crate::dpi::make_aware();
    let platform = WindowsPlatform::new(Duration::from_secs(5));
    let mut platform = platform.expect("UI Automation starts on a desktop");
    platform
        .draw(&agents_drawing(Mode::Guide))
        .expect("it is drawn");
    assert!(drawing_window().is_some_and(shows), "the drawing shows");
    let looks = spawn(looks_at_the_question);
    let question =
        "offhand test: a question while a drawing is on the screen. It closes by itself.";
    let answer = platform.confirm(question, Duration::from_secs(2));
    let looked = looks.join().expect("the thread that looks ends");
    let back = drawing_window().is_some_and(shows);
    platform
        .draw(&Drawing::default())
        .expect("it is taken away");
    assert!(drawing_window().is_none(), "it is gone");
    let [alone, above, on_top, whole, behind] = looked.expect("the question shows");
    assert!(alone, "no drawing shows while the question does");
    assert!(back, "the drawing is back after the question");
    println!(
        "RAN: with a drawing on the screen the question showed alone; it was shown above the \
         others: {above}, was the window at its own middle: {on_top}, was whole on a display: \
         {whole}, and was not in front: {behind}. It said {answer:?}"
    );
}

#[test]
#[ignore = "draws on the real desktop and asks a question that closes itself after three seconds"]
fn nothing_another_platform_drew_shows_while_one_asks_and_it_is_back_after() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    crate::dpi::make_aware();
    let asking = WindowsPlatform::new(Duration::from_secs(5));
    let mut asking = asking.expect("UI Automation starts on a desktop");
    // What a second session of this offhand drew, in a window of its own: a
    // frame that stays, and what goes by itself after a second.
    let lasting = Form {
        colour: Colour::Orange,
        parts: frame(AROUND),
    };
    let edge = lasting.parts[0];
    let drawing = Drawing {
        forms: vec![lasting],
        labels: Vec::new(),
        brief: Some(said(Duration::from_secs(1))),
    };
    let mut other = Drawn::new().expect("a window to draw in");
    other.draw(&drawing).expect("it is drawn");
    let window = drawing_window().expect("the window of the drawing");
    assert!(shows(window), "the drawing shows");
    let drawn = window.0 as usize;
    let during = spawn(move || {
        let window = HWND(drawn as *mut c_void);
        let question = question_window()?;
        let hidden = came(|| !shows(window)) && shows(question);
        // Nothing new is drawn meanwhile.
        other.draw(&drawing).expect("it is taken");
        sleep(Duration::from_millis(300));
        let unseen = !shows(window) && shows(question);
        Some((hidden, unseen, other))
    });
    let question = "offhand test: a question while another session has a drawing on the screen. \
                    It closes by itself.";
    let answer = asking.confirm(question, Duration::from_secs(3));
    let during = during.join().expect("the thread that looks ends");
    let (hidden, unseen, other) = during.expect("the question shows");
    let back = came(|| shows(window));
    let kept = of_the_drawing(window, edge.x, edge.y);
    let passed = !of_the_drawing(window, FILLED.x + 5, FILLED.y + 5);
    drop(other);
    assert!(
        hidden,
        "what another platform drew is hidden while one asks"
    );
    assert!(unseen, "what it draws meanwhile does not show");
    assert!(
        back,
        "the drawing is back after the question, which said {answer:?}"
    );
    assert!(kept, "what stays of it is there again");
    assert!(passed, "what had its time during the question is not");
}

/// Set for the child of the test below, which draws and waits to be ended.
const DRAWS: &str = "OFFHAND_TEST_DRAWS_AND_WAITS";
const THIS: &str =
    "drawn::asked_tests::a_question_hides_what_another_offhand_drew_whose_thread_is_stopped";

/// The window of a drawing that the process `id` made.
fn drawing_of(id: u32) -> Option<HWND> {
    let mut last = None;
    loop {
        // SAFETY: the class is a constant string, no title is asked for, and
        // the handles are taken by value.
        let found = unsafe { FindWindowExW(None, last, w!("offhand drawing"), PCWSTR::null()) };
        let found = found.ok()?;
        let mut maker = 0;
        // SAFETY: the pointer is to `maker`, which the call fills.
        unsafe { GetWindowThreadProcessId(found, Some(&raw mut maker)) };
        if maker == id {
            return Some(found);
        }
        last = Some(found);
    }
}

/// How much of what is under the window shows through it: all of it for 0,
/// which is what a question leaves of a drawing.
fn through(window: HWND) -> Option<u8> {
    let mut through = 1;
    // SAFETY: the pointer is to `through`, which the call fills.
    let read = unsafe { GetLayeredWindowAttributes(window, None, Some(&raw mut through), None) };
    read.ok().map(|()| through)
}

#[test]
#[ignore = "starts itself again to draw on the real desktop, and asks a question that closes             itself after two seconds"]
fn a_question_hides_what_another_offhand_drew_whose_thread_is_stopped() {
    crate::dpi::make_aware();
    if std::env::var_os(DRAWS).is_some() {
        // The other offhand: it draws, and waits to be ended.
        let mut drawn = Drawn::new().expect("a window to draw in");
        let drawing = agents_drawing(Mode::Guide);
        drawn.draw(&drawing).expect("it is drawn");
        sleep(Duration::from_secs(60));
        // No guard runs: its thread may be stopped still.
        std::process::exit(0);
    }
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let other = Command::new(std::env::current_exe().expect("this program has a path"))
        .args(["--ignored", "--exact", THIS, "--nocapture"])
        .env(DRAWS, "1")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let mut other = other.expect("this program starts again");
    let drew = came(|| drawing_of(other.id()).is_some_and(shows));
    let window = drawing_of(other.id());
    // Its thread is stopped: it looks no more, and takes no message.
    let stopped = window.and_then(|window| {
        // SAFETY: the calls take the handle and numbers by value, and the
        // handle of the thread is this test's own, closed once.
        unsafe {
            let thread = GetWindowThreadProcessId(window, None);
            let thread = Owned::new(OpenThread(THREAD_SUSPEND_RESUME, false, thread).ok()?);
            (SuspendThread(*thread) != u32::MAX).then_some((window, thread))
        }
    });
    let before = window.and_then(through);
    let seen = window.map(|window| window.0 as usize);
    let during = spawn(move || {
        let question = question_window()?;
        let window = HWND(seen? as *mut c_void);
        let showed = came(|| shows(question));
        Some((through(window), showed))
    });
    let question = "offhand test: a question while another offhand, whose thread is stopped, has \
                    a drawing on the screen. It closes by itself.";
    let answer = crate::dialog::ask(question, Duration::from_secs(2));
    let during = during.join().expect("the thread that looks ends");
    // Nothing shows it again but its own thread.
    let after = window.and_then(through);
    let back = stopped.is_some_and(|(window, thread)| {
        // SAFETY: the handle is the one that stopped the thread.
        unsafe { ResumeThread(*thread) };
        came(|| through(window) == Some(u8::MAX) && shows(window))
    });
    _ = other.kill();
    _ = other.wait();
    assert!(drew, "the other offhand draws");
    assert_eq!(
        before,
        Some(u8::MAX),
        "its drawing shows, and it is stopped"
    );
    assert_eq!(
        during,
        Some((Some(0), true)),
        "nothing of it shows while the question does, which said {answer:?}"
    );
    assert_eq!(after, Some(0), "nor after, while its thread is stopped");
    assert!(back, "its own look shows it again once it runs");
}

#[test]
#[ignore = "makes a desktop of its own and draws on the real one for a moment"]
fn what_an_agent_on_its_own_desktop_says_is_drawn_on_the_persons() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    crate::dpi::make_aware();
    let persons = desktop_of(this_thread());
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let own = platform.own_desktop().expect("it has a desktop").to_owned();
    let drawing = Drawing {
        brief: Some(said(Duration::from_secs(10))),
        ..Drawing::default()
    };
    platform.draw(&drawing).expect("it is drawn");
    // A thread started here is on the desktop this program started on, and
    // looks for the window there.
    let landed = spawn(|| {
        let window = drawing_window()?;
        // SAFETY: the call takes the handle by value and only looks.
        let thread = unsafe { GetWindowThreadProcessId(window, None) };
        Some((desktop_of(thread), shows(window)))
    });
    let landed = landed.join().expect("the thread that looks ends");
    platform
        .draw(&Drawing::default())
        .expect("it is taken away");
    drop(platform);
    match landed {
        Some((on, shown)) if on == persons => println!(
            "RAN: what an agent on its own desktop {own:?} says is drawn on {on:?}, the \
             person's, and shows there: {shown}"
        ),
        other => println!(
            "NOT VERIFIED: where the text of an agent on its own desktop {own:?} is drawn: \
             {other:?}, and the person's is {persons:?}"
        ),
    }
}
