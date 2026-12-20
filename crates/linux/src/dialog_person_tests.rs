//! Who answers the question window, on a real X server with no window
//! manager. Ignored by default; `platform_tests` says how to run them.
//!
//! The person is an XTEST event that names the server's stand-in mouse
//! (`dialog_live_device`), the one way a virtual server gives to reach Yes
//! and No. What must not answer is a plain XTEST click, an event that names
//! a master pointer, and a master pointer made after the window was up.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, sleep};
use std::time::{Duration, Instant};

use offhand_core::error::Error;
use offhand_core::platform::Answer;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    ClientMessageEvent, ConnectionExt as _, EventMask, MOTION_NOTIFY_EVENT, Window as Id,
};

use crate::capture_tests::done;
use crate::dialog_judge::GRACE;
use crate::dialog_live_device::{
    Master, Released, click, device_button, middle, mixed, mouse, on_screen,
};
use crate::dialog_live_support::{Asked, ask, dialog, ink, reach, unmanaged, xtest_click};
use crate::dialog_paint::Rect;
use crate::input::fake;
use crate::platform_tests::{turn, wait_for};
use crate::x11::Desktop;

const QUESTION: &str = "HELLO\nWORLD";
const LONG: Duration = Duration::from_secs(30);

/// The window of a question put with the deadline `wait`, drawn and past
/// its grace time.
fn up(own: &Desktop, wait: Duration) -> (Id, Asked) {
    unmanaged(own);
    let asked = ask(QUESTION, wait);
    let window = wait_for(|| dialog(own)).expect("the question window opens");
    ink(own, window);
    sleep(GRACE + Duration::from_millis(200));
    (window, asked)
}

fn answer(asked: Asked) -> (Result<Answer, Error>, Duration) {
    asked.join().expect("the question ends")
}

fn is(answer: &Result<Answer, Error>, want: Answer) -> bool {
    matches!(answer, Ok(got) if *got == want)
}

#[test]
#[ignore = "starts a question window on the X display and posts XTEST input"]
fn a_person_clicks_yes_and_no() {
    let _turn = turn();
    let own = reach();
    for (at, want) in [(1, Answer::Yes), (0, Answer::No)] {
        let (window, asked) = up(&own, LONG);
        let button = middle(on_screen(&own, window)[at]);
        click(&own, mouse(&own), 1, (button, button));
        let (got, took) = answer(asked);
        assert!(
            is(&got, want) && took < Duration::from_secs(10),
            "{got:?} {took:?}"
        );
    }
    println!("RAN: a click through the stand-in mouse on Yes is Yes, on No is No");
}

/// A point just outside each edge of `rect`, and one just inside each of
/// two opposite corners.
fn around(rect: Rect) -> [Point; 4] {
    let (mx, my) = middle(rect);
    [
        (rect.x - 1, my),
        (rect.x + rect.width, my),
        (mx, rect.y - 1),
        (mx, rect.y + rect.height),
    ]
}

type Point = (i32, i32);

#[test]
#[ignore = "starts a question window on the X display and posts XTEST input"]
fn only_a_whole_click_of_button_one_inside_a_button_answers() {
    let _turn = turn();
    let own = reach();
    let device = mouse(&own);
    let _released = Released::new(&own, device);
    for (at, want) in [(1, Answer::Yes), (0, Answer::No)] {
        let (window, asked) = up(&own, LONG);
        let [no, yes] = on_screen(&own, window);
        let (mine, other) = if at == 1 { (yes, no) } else { (no, yes) };
        let (here, there) = (middle(mine), middle(other));
        let outside = around(mine);
        // Other buttons of the mouse; a press on one and a release on the
        // other; a press inside and a release just outside each edge, and
        // the reverse.
        // After each click the question is still up: the question looks at
        // the server every 10 ms, so a wait shows an answer that came.
        let still_up = |what: &str| {
            sleep(Duration::from_millis(80));
            assert!(dialog(&own).is_some(), "{what} answered");
        };
        for number in [2, 3] {
            click(&own, device, number, (here, here));
            still_up("a click of another button");
        }
        // A press of another button and the release of button 1, and the
        // reverse: no whole click of button 1.
        mixed(&own, device, (2, 1), here);
        still_up("button 2 down, button 1 up");
        mixed(&own, device, (1, 2), here);
        still_up("button 1 down, button 2 up");
        // Button 1 is down outside the button, button 2 goes down and button
        // 1 comes up inside it: the press of button 2 is no press of 1.
        let (out, at) = (outside[0], |(x, y): Point| {
            (i16::try_from(x).expect("x"), i16::try_from(y).expect("y"))
        });
        fake(&own, MOTION_NOTIFY_EVENT, 0, at(out).0, at(out).1).expect("a move");
        device_button(&own, device, true, 1, at(out));
        fake(&own, MOTION_NOTIFY_EVENT, 0, at(here).0, at(here).1).expect("a move");
        device_button(&own, device, true, 2, at(here));
        device_button(&own, device, false, 1, at(here));
        device_button(&own, device, false, 2, at(here));
        still_up("button 2 down and button 1 up inside");
        // A release inside the button with no press of its own after a
        // press inside and a release outside: the first press is spent.
        click(&own, device, 1, (here, outside[0]));
        still_up("a press inside and a release outside");
        fake(&own, MOTION_NOTIFY_EVENT, 0, at(here).0, at(here).1).expect("a move");
        device_button(&own, device, false, 1, at(here));
        still_up("a release inside with no press of its own");
        click(&own, device, 1, (here, there));
        still_up("a press here and a release on the other button");
        click(&own, device, 1, (there, here));
        still_up("a press on the other button and a release here");
        for edge in outside {
            click(&own, device, 1, (here, edge));
            still_up("a release just outside an edge");
            click(&own, device, 1, (edge, here));
            still_up("a press just outside an edge");
            click(&own, device, 1, (edge, edge));
            still_up("a click just outside an edge");
        }
        // The first and the last pixel of the button are inside it.
        let corners = (
            (mine.x, mine.y),
            (mine.x + mine.width - 1, mine.y + mine.height - 1),
        );
        click(&own, device, 1, corners);
        let (got, _) = answer(asked);
        assert!(is(&got, want), "{got:?}");
    }
    println!(
        "RAN: buttons 2 and 3, a press and release on different buttons or just outside any edge: no answer; corner to corner of a button: its answer"
    );
}

#[test]
#[ignore = "starts a question window on the X display and posts XTEST input"]
fn a_press_inside_the_grace_time_is_ignored() {
    let _turn = turn();
    let own = reach();
    unmanaged(&own);
    let asked = ask(QUESTION, LONG);
    // Without a window manager the window is where it opens: no wait for a
    // settled place, so the click is as early as a test can make it.
    let window = loop {
        if let Some(window) = dialog(&own) {
            break window;
        }
        sleep(Duration::from_millis(2));
    };
    let found = Instant::now();
    let yes = middle(on_screen_now(&own, window)[1]);
    click(&own, mouse(&own), 1, (yes, yes));
    assert!(
        found.elapsed() < GRACE - Duration::from_millis(100),
        "too slow to test: {:?}",
        found.elapsed()
    );
    sleep(Duration::from_millis(100));
    assert!(dialog(&own).is_some(), "an early click is no answer");
    // A press in the grace time and the release after it is no answer either.
    let at = |value: i32| i16::try_from(value).expect("on the screen");
    device_button(&own, mouse(&own), true, 1, (at(yes.0), at(yes.1)));
    assert!(
        found.elapsed() < GRACE - Duration::from_millis(50),
        "too slow to test"
    );
    sleep(GRACE.saturating_sub(found.elapsed()) + Duration::from_millis(300));
    device_button(&own, mouse(&own), false, 1, (at(yes.0), at(yes.1)));
    sleep(Duration::from_millis(100));
    assert!(
        dialog(&own).is_some(),
        "a press in the grace time is no answer"
    );
    sleep(Duration::from_millis(100));
    click(&own, mouse(&own), 1, (yes, yes));
    let (got, _) = answer(asked);
    assert!(is(&got, Answer::Yes), "{got:?}");
    println!(
        "RAN: a click {:?} after the window showed was ignored; the same click after {GRACE:?} was Yes",
        found.elapsed()
    );
}

/// The buttons now, with no wait for the place to settle.
fn on_screen_now(own: &Desktop, window: Id) -> [Rect; 2] {
    let conn = own.conn();
    let at = conn
        .translate_coordinates(window, own.root, 0, 0)
        .expect("a request")
        .reply()
        .expect("an answer");
    let size = conn
        .get_geometry(window)
        .expect("a request")
        .reply()
        .expect("an answer");
    crate::dialog_paint::buttons(size.width.into(), size.height.into()).map(|rect| Rect {
        x: rect.x + i32::from(at.dst_x),
        y: rect.y + i32::from(at.dst_y),
        ..rect
    })
}

#[test]
#[ignore = "starts a question window on the X display and posts XTEST input"]
fn a_master_pointer_named_or_made_late_does_not_answer() {
    let _turn = turn();
    let own = reach();
    let wait = Duration::from_millis(2500);
    // A: XTEST that names the master pointer as the device.
    let (window, asked) = up(&own, wait);
    let yes = middle(on_screen(&own, window)[1]);
    click(&own, 2, 1, (yes, yes));
    let (got, took) = answer(asked);
    assert!(
        is(&got, Answer::TimedOut) && took >= wait,
        "{got:?} {took:?}"
    );
    // B: a master made after the window is up, the client's pointer set to
    // it, the pointer warped over Yes, and a plain XTEST click.
    let (window, asked) = up(&own, wait);
    {
        let master = Master::add(&own);
        master.take_over(middle(on_screen(&own, window)[1]));
        xtest_click(&own, window, 1);
        let (got, took) = answer(asked);
        assert!(
            is(&got, Answer::TimedOut) && took >= wait,
            "{got:?} {took:?}"
        );
    }
    // C: the same, and the stand-in mouse moved to that master first.
    let (window, asked) = up(&own, wait);
    {
        let master = Master::add(&own);
        master.attach(mouse(&own));
        master.take_over(middle(on_screen(&own, window)[1]));
        click(&own, mouse(&own), 1, (yes, yes));
        let (got, took) = answer(asked);
        assert!(
            is(&got, Answer::TimedOut) && took >= wait,
            "{got:?} {took:?}"
        );
    }
    println!(
        "RAN: XTEST naming the master pointer, a master made after the window was up, and the mouse moved to it: each ended in the deadline, not Yes"
    );
}

#[test]
#[ignore = "starts a question window on the X display, flooded by a second client"]
fn a_flood_of_events_does_not_hold_the_question_past_its_deadline() {
    let _turn = turn();
    let own = reach();
    let wait = Duration::from_millis(3500);
    let (window, asked) = up(&own, wait);
    let stop = Arc::new(AtomicBool::new(false));
    let flood = {
        let (stop, other) = (Arc::clone(&stop), reach());
        thread::spawn(move || {
            let message = ClientMessageEvent::new(32, window, other.atoms._NET_WM_NAME, [0; 5]);
            while !stop.load(Ordering::Relaxed) {
                // The window goes with the answer: an error then is the end.
                _ = other
                    .conn()
                    .send_event(false, window, EventMask::NO_EVENT, message);
                _ = other.conn().flush();
            }
        })
    };
    let (got, took) = answer(asked);
    stop.store(true, Ordering::Relaxed);
    flood.join().expect("the flood ends");
    assert!(is(&got, Answer::TimedOut), "{got:?}");
    // `up` has used part of the wait already; the deadline is the question's own.
    assert!(took < wait + Duration::from_millis(400), "{took:?}");
    println!(
        "RAN: a second client flooding the window; the question still ended at its deadline ({took:?} of {wait:?})"
    );
}

#[test]
#[ignore = "starts a question window on the X display and destroys it from a second client"]
fn a_window_destroyed_by_another_client_is_a_no() {
    let _turn = turn();
    let own = reach();
    let (window, asked) = up(&own, LONG);
    let other = reach();
    done(other.conn().destroy_window(window));
    other
        .conn()
        .get_input_focus()
        .expect("a request")
        .reply()
        .expect("an answer");
    let (got, took) = answer(asked);
    assert!(
        is(&got, Answer::No) && took < Duration::from_secs(10),
        "{got:?} {took:?}"
    );
    println!("RAN: the question's window destroyed by a second client ended in No");
}
