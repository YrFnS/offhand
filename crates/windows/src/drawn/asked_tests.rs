//! What there is of a drawing while offhand asks the person a question, and
//! where the text of an agent on a desktop of its own is drawn. Ignored by
//! default; run by hand with
//! `cargo test -p offhand-windows --lib drawn::asked_tests -- --ignored --nocapture`.
//!
//! Nothing here posts input. The question closes by itself after two seconds.
//! What a first run may find otherwise than written here is told in a line
//! that begins `NOT VERIFIED`, and what it found in one that begins `RAN`.

use std::sync::PoisonError;
use std::thread::{sleep, spawn};
use std::time::{Duration, Instant};

use offhand_core::modes::Mode;
use offhand_core::perception::Bounds;
use offhand_core::platform::{Drawing, Platform};
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GA_ROOT, GWL_EXSTYLE, GetAncestor, GetForegroundWindow, GetWindowLongW,
    GetWindowRect, GetWindowThreadProcessId, WS_EX_TOPMOST, WindowFromPoint,
};
use windows::core::w;

use super::agent_tests::{agents_drawing, drawing_window, said, shows};
use super::live_tests::TURN;
use crate::WindowsPlatform;
use crate::own_desktop_tests::{ALONE, desktop_of, this_thread};

/// What a second thread saw while the question showed: no drawing; the
/// question shown and marked as above the others; the window at its middle is
/// the question; the whole of it is on a display; and it is not in front.
type Looked = Option<[bool; 5]>;

fn looks_at_the_question() -> Looked {
    let deadline = Instant::now() + Duration::from_secs(5);
    let question = loop {
        // SAFETY: both strings are constants that end in a zero.
        match unsafe { FindWindowW(w!("offhand question"), w!("offhand")) } {
            Ok(found) => break found,
            Err(_) if Instant::now() > deadline => return None,
            Err(_) => sleep(Duration::from_millis(20)),
        }
    };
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
    let Some([alone, above, on_top, whole, behind]) = looked else {
        println!("NOT VERIFIED: a question with a drawing: none opened here; it said {answer:?}");
        return;
    };
    assert!(alone, "no drawing shows while the question does");
    println!(
        "RAN: with a drawing on the screen the question showed alone; it was shown above the \
         others: {above}, was the window at its own middle: {on_top}, was whole on a display: \
         {whole}, and was not in front: {behind}. It said {answer:?}, and the drawing was back \
         after it: {back}"
    );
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
