//! Why a click that offhand posts on OK is no answer: the question's own
//! account of each press and release it read. A question that drops every
//! press, a person's too, would pass a test that only waits for no answer,
//! so this one reads the reason: the posted press was in time and on OK,
//! and was dropped for nothing but where it came from.
//!
//! The one test here shows the question on the real desktop, moves the
//! pointer to its OK, clicks there twice with the input offhand posts and
//! puts the pointer back. It clicks only where the question is what shows.
//! It is ignored by default; run it by hand with
//! `cargo test -p offhand-windows --lib clicked_tests -- --ignored --nocapture`.

use std::sync::{Mutex, PoisonError};
use std::thread::{sleep, spawn};
use std::time::{Duration, Instant};

use offhand_core::actions::Button as MouseButton;
use offhand_core::platform::{Answer, InputEvent, Platform};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::{IMDT_MOUSE, IMO_INJECTED};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetCursorPos, GetDlgItem, IDOK, IsWindowVisible,
};
use windows::core::w;

use super::shown_tests::place;
use super::{Button, CLASS, Click, GRACE, Verdict};
use crate::own_desktop_tests::ALONE;
use crate::{WindowsPlatform, window_list};

/// One press or release as the question read it.
#[derive(Debug, Clone, Copy)]
struct Read {
    /// The time Windows stamped on the message.
    stamped: u32,
    /// The clock of Windows when the window was shown, and when the
    /// message was read.
    shown: u32,
    read: u32,
    click: Click,
    verdict: Verdict,
}

/// What every question of this test program read, in order.
static READS: Mutex<Vec<Read>> = Mutex::new(Vec::new());

/// Called by the question for each press and release it judges.
pub(super) fn note(stamped: u32, shown: u32, click: Click, verdict: Verdict) {
    // SAFETY: the call takes no argument.
    let read = unsafe { GetTickCount() };
    let mut reads = READS.lock().unwrap_or_else(PoisonError::into_inner);
    reads.push(Read {
        stamped,
        shown,
        read,
        click,
        verdict,
    });
}

/// Each press and release the questions of this test program read since
/// this was asked last, with what they made of it.
pub(super) fn clicks() -> Vec<(Click, Verdict)> {
    let mut reads = READS.lock().unwrap_or_else(PoisonError::into_inner);
    let read = reads.drain(..).map(|read| (read.click, read.verdict));
    read.collect()
}

/// The question once Windows shows it with its OK, and OK's middle.
pub(super) fn question_with_ok() -> (HWND, POINT) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        // SAFETY: both strings are constants that end in a zero, and a
        // handle that names no window makes a call fail.
        let found = unsafe {
            FindWindowW(CLASS, w!("offhand"))
                .ok()
                .filter(|found| IsWindowVisible(*found).as_bool())
                .and_then(|found| Some((found, GetDlgItem(Some(found), IDOK.0).ok()?)))
                .filter(|(_, ok)| IsWindowVisible(*ok).as_bool())
        };
        if let Some((found, ok)) = found {
            let ok = place(ok);
            let middle = POINT {
                x: (ok.left + ok.right) / 2,
                y: (ok.top + ok.bottom) / 2,
            };
            return (found, middle);
        }
        assert!(Instant::now() < deadline, "no question opened");
        sleep(Duration::from_millis(5));
    }
}

pub(super) fn pointer() -> POINT {
    let mut at = POINT::default();
    // SAFETY: the pointer is to `at`, which the call fills.
    unsafe { GetCursorPos(&raw mut at) }.expect("the pointer is somewhere");
    at
}

/// Clicks OK of the question twice with the input offhand posts: at once,
/// and after the time in which a press is ignored anyway. Says how many of
/// the two it posted, which it does only where the question shows.
fn clicks_ok_twice() -> (POINT, u32) {
    let poster = WindowsPlatform::new(Duration::from_secs(5));
    let mut poster = poster.expect("UI Automation starts on a desktop");
    let home = pointer();
    let (question, ok) = question_with_ok();
    let found = Instant::now();
    let mut post = |event, pause| {
        poster.input(&event).expect("offhand posts it");
        sleep(Duration::from_millis(pause));
    };
    let mut posted = 0;
    for after in [Duration::ZERO, GRACE + Duration::from_millis(500)] {
        sleep(after.saturating_sub(found.elapsed()));
        post(InputEvent::PointerMove { x: ok.x, y: ok.y }, 20);
        let at = pointer();
        if (at.x, at.y) == (ok.x, ok.y) && window_list::shows_at(question, at.x, at.y) {
            post(InputEvent::ButtonDown(MouseButton::Left), 20);
            post(InputEvent::ButtonUp(MouseButton::Left), 20);
            posted += 1;
        }
    }
    sleep(Duration::from_millis(300));
    post(
        InputEvent::PointerMove {
            x: home.x,
            y: home.y,
        },
        0,
    );
    (ok, posted)
}

#[test]
#[ignore = "shows offhand's question on the real desktop, moves the pointer to its OK and clicks \
            there with posted input"]
fn a_click_that_offhand_posts_on_ok_is_in_time_and_on_ok_and_is_dropped_for_its_origin() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let wait = Duration::from_secs(4);
    READS.lock().unwrap_or_else(PoisonError::into_inner).clear();
    let clicking = spawn(clicks_ok_twice);
    // The poster starts first, so that its first click comes at once.
    sleep(Duration::from_secs(1));
    let started = Instant::now();
    let answer = crate::dialog::ask("A test of offhand. It closes itself.", wait);
    let waited = started.elapsed();
    let (ok, posted) = clicking.join().expect("the clicking thread ends");
    let reads = READS.lock().unwrap_or_else(PoisonError::into_inner).clone();

    println!(
        "RAN: offhand clicked {posted} times at {:?}, the middle of OK; the question answered \
         {answer:?} after {} ms and read {} presses and releases:",
        (ok.x, ok.y),
        waited.as_millis(),
        reads.len()
    );
    for read in &reads {
        let Click {
            release, from, on, ..
        } = read.click;
        println!(
            "RAN: {}: stamped {} by Windows, the window shown at {}, read at {}: {} ms after \
             it was shown and {} ms before it was read; on {on:?}; device {}, origin {} -> {:?}",
            if release { "release" } else { "press" },
            read.stamped,
            read.shown,
            read.read,
            read.stamped.wrapping_sub(read.shown) as i32,
            read.read.wrapping_sub(read.stamped) as i32,
            from.deviceType.0,
            from.originId.0,
            read.verdict
        );
    }

    assert_eq!(
        posted, 2,
        "both clicks were on OK, where the question shows"
    );
    assert_eq!(answer, Ok(Answer::TimedOut), "a posted click is no answer");
    assert!(waited >= wait, "it stayed to its deadline: {waited:?}");
    assert_eq!(reads.len(), 4, "each press and release was read");
    for read in &reads {
        // One clock: a message is stamped after the window was shown and
        // a moment before it is read.
        let since_shown = read.stamped.wrapping_sub(read.shown) as i32;
        let until_read = read.read.wrapping_sub(read.stamped) as i32;
        assert!((0..4000).contains(&since_shown), "{read:?}");
        assert!((0..1000).contains(&until_read), "{read:?}");
        assert_eq!(read.click.on, Some(Button::Yes), "on OK: {read:?}");
        let from = read.click.from;
        assert_eq!((from.deviceType, from.originId), (IMDT_MOUSE, IMO_INJECTED));
    }
    for late in &reads[2..] {
        assert!(late.click.after >= GRACE, "in time: {late:?}");
        assert_eq!(late.verdict, Verdict::NotFromADevice, "{late:?}");
    }
    if reads[0].click.after >= GRACE {
        println!(
            "NOT VERIFIED: a press in the first {} ms: the first one came {} ms after the \
             window was shown",
            GRACE.as_millis(),
            reads[0].click.after.as_millis()
        );
        return;
    }
    assert_eq!(reads[0].verdict, Verdict::TooEarly, "{:?}", reads[0]);
    println!(
        "RAN: the press {} ms after the window was shown was too early; the one {} ms after \
         it was in time and on OK, and was dropped only for its origin",
        reads[0].click.after.as_millis(),
        reads[2].click.after.as_millis()
    );
}
