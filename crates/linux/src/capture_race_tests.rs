//! Pictures of a window while another program covers, moves and resizes
//! it, on a real X server. Ignored by default; `platform_tests` says how
//! to run them. They need the X server alone: no window manager, no GTK
//! and no accessibility bus.
//!
//! The window is the test's own, in one colour, and no window manager is
//! asked about it. A second connection, on a thread of its own, does to it
//! what a program on the desktop can do at any moment, as fast as the
//! server takes it, while the pictures are taken. A picture must hold the
//! window's pixels alone, whatever went on around the read.

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, sleep};
use std::time::{Duration, Instant};

use offhand_core::error::ErrorCode;
use offhand_core::perception::Bounds;
use x11rb::protocol::xproto::{ConfigureWindowAux, ConnectionExt as _, Window as Id};

use crate::capture;
use crate::capture_own_tests::made;
use crate::capture_tests::{GREEN, colours, done, in_front, stay_connected};
use crate::platform_tests::{PATIENCE, turn};
use crate::x11::Desktop;

/// How many pictures each test takes.
const PICTURES: usize = 500;
/// Where the window is, and where it is moved to and back from.
const HOME: Bounds = at(200, 150, 300, 200);
const AWAY: Bounds = at(700, 600, 300, 200);
/// What it is resized to and back from.
const SMALL: Bounds = at(200, 150, 150, 100);

pub(crate) const fn at(x: i32, y: i32, width: u32, height: u32) -> Bounds {
    Bounds {
        x,
        y,
        width,
        height,
    }
}

/// What the second connection does over and over, to the window and to
/// the window in front of it, which starts out not shown.
type Disturb = fn(&Desktop, Id, Id);

/// Takes `PICTURES` pictures of the window while `disturb` goes on, and
/// holds each to be at a place the window has and of its colour in every
/// pixel. `covers` says whether the other window is ever shown: only then
/// may a picture be refused, as one of a covered window is.
fn undisturbed(what: &str, covers: bool, disturb: Disturb) {
    let _turn = turn();
    stay_connected();
    let desktop = Desktop::open(PATIENCE).expect("the connection that takes the pictures");
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    let window = made(&own, own.root, HOME, 0, false).expect("a window");
    done(own.conn().map_window(window));
    let cover = in_front(&own, at(250, 180, 200, 150));
    done(own.conn().unmap_window(cover));

    let stop = AtomicBool::new(false);
    let (mut pictures, mut refused, mut wrong) = (0, 0, Vec::new());
    thread::scope(|scope| {
        scope.spawn(|| {
            let other = Desktop::open(PATIENCE).expect("the connection that disturbs");
            while !stop.load(Ordering::Relaxed) {
                disturb(&other, window, cover);
            }
        });
        for _ in 0..PICTURES {
            match capture::window(&desktop, window) {
                Ok(picture) => {
                    let all = (picture.bounds.width * picture.bounds.height) as usize;
                    let solid = colours(&picture).get(&GREEN) == Some(&all);
                    let placed = [HOME, AWAY, SMALL].contains(&picture.bounds);
                    if solid && placed {
                        pictures += 1;
                    } else {
                        wrong.push(format!("{:?} {:?}", picture.bounds, colours(&picture)));
                    }
                }
                Err(error) => {
                    let covered = error.code == ErrorCode::Unsupported
                        && error.message.contains("another window is in front");
                    if covers && covered {
                        refused += 1;
                    } else {
                        wrong.push(format!("{error:?}"));
                    }
                }
            }
        }
        stop.store(true, Ordering::Relaxed);
    });
    let first = wrong.first();
    assert!(
        wrong.is_empty(),
        "{} of {PICTURES} were not the window's own: {first:?}",
        wrong.len()
    );
    assert!(pictures > 0, "every picture was refused");
    println!(
        "RAN: {what}: {pictures} pictures, each of the window's own pixels alone, and \
         {refused} refused as covered"
    );
}

fn shown_for(other: &Desktop, cover: Id, shown: Duration, hidden: Duration) {
    done(other.conn().map_window(cover));
    sleep(shown);
    done(other.conn().unmap_window(cover));
    sleep(hidden);
}

fn set(other: &Desktop, window: Id, to: Bounds) {
    let to = ConfigureWindowAux::new()
        .x(to.x)
        .y(to.y)
        .width(to.width)
        .height(to.height);
    done(other.conn().configure_window(window, &to));
    sleep(Duration::from_micros(200));
}

/// Holds the server to answer a program that is not the one taking the
/// pictures: it is let go.
fn let_go(own: &Desktop) {
    let asked = own.conn().get_input_focus().expect("a request");
    asked.reply().expect("the server answers another program");
}

#[test]
#[ignore = "shows windows of its own on the X display"]
fn the_server_is_held_for_one_read_and_let_go_however_it_ends() {
    let _turn = turn();
    stay_connected();
    let desktop = Desktop::open(PATIENCE).expect("the connection that takes the pictures");
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    for size in [HOME, at(0, 0, 1280, 1024)] {
        let window = made(&own, own.root, size, 0, false).expect("a window");
        done(own.conn().map_window(window));
        let (mut fastest, mut slowest) = (Duration::MAX, Duration::ZERO);
        for _ in 0..200 {
            let began = Instant::now();
            capture::sent(&desktop, window).expect("the window's pixels");
            let took = began.elapsed();
            (fastest, slowest) = (fastest.min(took), slowest.max(took));
            let_go(&own);
        }
        println!(
            "RAN: the server was held for {fastest:?} at best and {slowest:?} at worst of 200 \
             reads of a window of {}x{}",
            size.width, size.height
        );
        // A picture that is refused, and one of a window that is gone.
        let cover = in_front(&own, size);
        capture::sent(&desktop, window).expect_err("the window is covered");
        let_go(&own);
        done(own.conn().destroy_window(cover));
        done(own.conn().destroy_window(window));
        capture::sent(&desktop, window).expect_err("the window is gone");
        let_go(&own);
    }
}

#[test]
#[ignore = "shows windows of its own on the X display and covers one over and over"]
fn a_window_covered_and_uncovered_all_the_time_gives_its_own_pixels_or_none() {
    undisturbed(
        "covered and uncovered every 200 microseconds",
        true,
        |other, _, cover| {
            let pause = Duration::from_micros(200);
            shown_for(other, cover, pause, pause);
        },
    );
}

#[test]
#[ignore = "shows windows of its own on the X display and covers one for a moment at a time"]
fn a_window_covered_for_a_moment_now_and_then_gives_its_own_pixels_or_none() {
    undisturbed(
        "covered for 100 microseconds every 3 ms",
        true,
        |other, _, cover| {
            shown_for(
                other,
                cover,
                Duration::from_micros(100),
                Duration::from_millis(3),
            );
        },
    );
}

#[test]
#[ignore = "shows a window of its own on the X display and moves it over and over"]
fn a_window_moved_away_and_back_is_captured_where_it_is() {
    undisturbed("moved away and back", false, |other, window, _| {
        set(other, window, AWAY);
        set(other, window, HOME);
    });
}

#[test]
#[ignore = "shows a window of its own on the X display and resizes it over and over"]
fn a_window_resized_and_back_is_captured_at_the_size_it_has() {
    undisturbed("resized and back", false, |other, window, _| {
        set(other, window, SMALL);
        set(other, window, HOME);
    });
}
