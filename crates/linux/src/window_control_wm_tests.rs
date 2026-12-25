//! Windows of the test's own changed as a whole on a real X server under
//! openbox. Ignored by default; `platform_tests` says how to run them and
//! what they need. Each test starts the window manager, when the display
//! has none, and stops the one it started; the windows are made over a
//! connection of the test's own and go with it.

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::WindowChange;
use offhand_core::error::ErrorCode;
use offhand_core::platform::{Placed, Platform, WindowHandle, WindowState};
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask, PropMode, Window as Id,
};
use x11rb::wrapper::ConnectionExt as _;

use crate::LinuxPlatform;
use crate::capture_tests::{done, listed, stay_connected};
use crate::platform_tests::{PATIENCE, platform, turn, wait_for, window_manager};
use crate::window_control_tests::{MOVE, RESIZE, change, made, refused, shown};
use crate::window_request::Atoms;
use crate::x11::Desktop;

/// Longer than a window manager takes to bring a window where it goes:
/// openbox moved one for 160 ms.
const LATER: Duration = Duration::from_millis(300);

/// Sends a client message of `kind` about `window` to the window manager.
fn tell(own: &Desktop, window: Id, kind: &[u8], data: [u32; 5]) {
    let conn = own.conn();
    let kind = conn.intern_atom(false, kind).expect("an atom").reply();
    let kind = kind.expect("the atom's number").atom;
    let event = ClientMessageEvent::new(32, window, kind, data);
    let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
    done(conn.send_event(false, own.root, mask, event));
}

/// The first number of `property` of `window`.
fn number(own: &Desktop, window: Id, property: u32) -> Option<u32> {
    let read = own.property(window, property, 1).expect("a read")?;
    read.value32()?.next()
}

fn atoms(own: &Desktop) -> Atoms {
    let asked = Atoms::new(own.conn()).expect("atoms");
    asked.reply().expect("atoms")
}

/// The window the window manager says is in front, and the window the
/// server gives the keyboard to.
fn in_front(own: &Desktop, atoms: &Atoms) -> (Option<u32>, u32) {
    let asked = own.conn().get_input_focus().expect("a request");
    let keyboard = asked.reply().expect("the input focus").focus;
    (number(own, own.root, atoms._NET_ACTIVE_WINDOW), keyboard)
}

/// Holds `answered`, the answer to a change of `window`, to be what the
/// window still reads as once a window manager has had time to finish.
fn holds(platform: &mut LinuxPlatform, window: WindowHandle, answered: Placed, what: &str) {
    sleep(LATER);
    let later = platform.window(window, None).expect("the window is read");
    assert_eq!(answered, later, "{what}: answered while still changing");
}

/// ICCCM's `WM_NORMAL_HINTS` for `window`: eighteen numbers, the flags
/// first, the least and the most size sixth to ninth, the gravity last.
fn hint(own: &Desktop, window: Id, hints: [u32; 18]) {
    let (property, kind) = (AtomEnum::WM_NORMAL_HINTS, AtomEnum::WM_SIZE_HINTS);
    let conn = own.conn();
    done(conn.change_property32(PropMode::REPLACE, window, property, kind, &hints));
}

#[test]
#[ignore = "starts a window manager on the X display and changes two windows of its own"]
fn a_window_manager_moves_folds_and_fronts_a_window_and_no_workspace_is_switched() {
    let _turn = turn();
    stay_connected();
    let mut platform = platform();
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    // Shown before the window manager starts, which takes on the windows
    // it finds (see `capture_own_tests`).
    let (first, second) = (shown(&own), shown(&own));
    let _window_manager = window_manager(&mut platform);
    let (one, other) = (WindowHandle(first.into()), WindowHandle(second.into()));
    listed(&mut platform, |window| window.handle == one);
    listed(&mut platform, |window| window.handle == other);

    let moved = change(&mut platform, one, MOVE);
    let resized = change(&mut platform, one, RESIZE);
    assert_eq!((resized.bounds.x, resized.bounds.y), (150, 120));
    let relisted = listed(&mut platform, |window| window.handle == one);
    assert_eq!(relisted.bounds, resized.bounds);
    println!(
        "RAN: moved to {},{} and resized to {}x{} through _NET_MOVERESIZE_WINDOW, the window's \
         own corner where it was asked",
        moved.bounds.x, moved.bounds.y, resized.bounds.width, resized.bounds.height
    );

    let full = change(&mut platform, one, WindowChange::Maximize);
    let back = change(&mut platform, one, WindowChange::Restore);
    println!(
        "RAN: maximized to {}x{} and restored to {}x{} at {},{}",
        full.bounds.width,
        full.bounds.height,
        back.bounds.width,
        back.bounds.height,
        back.bounds.x,
        back.bounds.y
    );
    for to in [MOVE, RESIZE] {
        let full = change(&mut platform, one, WindowChange::Maximize);
        let kept = platform
            .window(one, Some(to))
            .expect("a maximized window is read");
        assert_eq!(
            kept, full,
            "`window {to}` asks nothing of a maximized window"
        );
        change(&mut platform, one, WindowChange::Restore);
    }

    change(&mut platform, other, WindowChange::Front);
    let folded = change(&mut platform, one, WindowChange::Minimize);
    let shown_again = change(&mut platform, one, WindowChange::Front);
    assert_eq!(shown_again.state, WindowState::Normal);
    println!(
        "RAN: minimized (in front: {}) and brought back by `window front` (in front: {})",
        folded.front, shown_again.front
    );
    change(&mut platform, one, WindowChange::Maximize);
    change(&mut platform, one, WindowChange::Minimize);
    let unfolded = change(&mut platform, one, WindowChange::Front);
    assert_eq!(unfolded.state, WindowState::Maximized);
    let unfolded = change(&mut platform, one, WindowChange::Restore);
    assert_eq!(unfolded.state, WindowState::Normal);
    println!(
        "RAN: a window minimized while maximized came back maximized by `window front` and \
         was then restored to neither"
    );

    change(&mut platform, other, WindowChange::Front);
    let fronted = change(&mut platform, one, WindowChange::Front);
    let behind = platform
        .window(other, None)
        .expect("the other window is read");
    assert!(fronted.front && !behind.front, "{fronted:?} {behind:?}");
    println!("RAN: `window front` through _NET_ACTIVE_WINDOW put the window in front");

    // The window goes to a second workspace while the person stays on the
    // first.
    change(&mut platform, other, WindowChange::Front);
    tell(&own, own.root, b"_NET_NUMBER_OF_DESKTOPS", [2, 0, 0, 0, 0]);
    tell(&own, first, b"_NET_WM_DESKTOP", [1, 2, 0, 0, 0]);
    let atoms = atoms(&own);
    let elsewhere =
        wait_for(|| (number(&own, first, atoms._NET_WM_DESKTOP) == Some(1)).then_some(()));
    elsewhere.expect("the window manager put the window on the second workspace");
    let current = || number(&own, own.root, atoms._NET_CURRENT_DESKTOP);
    let before = current();
    // A restore could map it. It is not minimized there, though openbox
    // marks it Iconic.
    let there = platform.window(one, None).expect("the window is read");
    assert_eq!(there.state, WindowState::Normal);
    for to in [WindowChange::Front, WindowChange::Restore] {
        let error = refused(platform.window(one, Some(to)), to);
        assert_eq!(error.code, ErrorCode::Refused, "{error:?}");
        assert!(error.message.contains("another workspace"), "{error:?}");
        sleep(LATER);
        assert_eq!(current(), before, "the person's workspace was switched");
        assert_eq!(number(&own, first, atoms._NET_WM_DESKTOP), Some(1));
        println!(
            "RAN: `window {to}` of a window on another workspace was refused and the workspace \
             stayed {before:?}: {}",
            error.message
        );
    }
}

#[test]
#[ignore = "starts a window manager on the X display and changes two windows of its own"]
fn only_the_front_and_a_window_brought_back_take_the_front_and_the_keyboard() {
    let _turn = turn();
    stay_connected();
    let mut platform = platform();
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    let (first, second) = (shown(&own), shown(&own));
    let _window_manager = window_manager(&mut platform);
    let (one, other) = (WindowHandle(first.into()), WindowHandle(second.into()));
    listed(&mut platform, |window| window.handle == one);
    listed(&mut platform, |window| window.handle == other);
    let atoms = atoms(&own);
    let (ours, theirs) = ((Some(first), first), (Some(second), second));

    // Another window in front, and the window minimized: `window front`
    // brings it back, in front and with the keyboard.
    change(&mut platform, other, WindowChange::Front);
    change(&mut platform, one, WindowChange::Minimize);
    assert_eq!(in_front(&own, &atoms), theirs);
    let back = change(&mut platform, one, WindowChange::Front);
    assert_eq!(back.state, WindowState::Normal);
    assert_eq!(in_front(&own, &atoms), ours);
    holds(
        &mut platform,
        one,
        back,
        "`window front` of a minimized window",
    );
    println!(
        "RAN: `window front` of a minimized window brought it back in front, with the keyboard"
    );

    // Maximized and restored behind another window, it takes neither.
    change(&mut platform, other, WindowChange::Front);
    let full = change(&mut platform, one, WindowChange::Maximize);
    holds(&mut platform, one, full, "`window maximize` behind");
    assert_eq!(in_front(&own, &atoms), theirs);
    let normal = change(&mut platform, one, WindowChange::Restore);
    holds(
        &mut platform,
        one,
        normal,
        "`window restore` of a maximized window",
    );
    assert!(!full.front && !normal.front, "{full:?} {normal:?}");
    assert_eq!(in_front(&own, &atoms), theirs);
    println!("RAN: maximized and restored behind another window, it stayed behind");

    // What `restore_takes_front` says, so core asks for no restore of a
    // minimized window. One that comes all the same, of a window minimized
    // after core looked, is refused and nothing is asked: the window stays
    // minimized, and the front and the keyboard stay where they were.
    assert!(platform.restore_takes_front());
    let folded = change(&mut platform, one, WindowChange::Minimize);
    assert_eq!(in_front(&own, &atoms), theirs);
    let restore = WindowChange::Restore;
    let error = refused(platform.window(one, Some(restore)), restore);
    assert_eq!(error.code, ErrorCode::Refused, "{error:?}");
    assert!(error.message.contains("run `window front`"), "{error:?}");
    holds(
        &mut platform,
        one,
        folded,
        "`window restore` of a minimized window",
    );
    assert_eq!(in_front(&own, &atoms), theirs);
    println!(
        "RAN: `window restore` of a minimized window was refused, and the window stayed \
         minimized and behind: {}",
        error.message
    );
}

#[test]
#[ignore = "starts a window manager on the X display and changes a window of its own 20 times"]
fn every_answer_is_of_a_window_that_has_stopped_changing() {
    let _turn = turn();
    stay_connected();
    let mut platform = platform();
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    let first = shown(&own);
    let _window_manager = window_manager(&mut platform);
    let one = WindowHandle(first.into());
    listed(&mut platform, |window| window.handle == one);

    for round in 0..20_u32 {
        let mut step = |to: WindowChange| {
            let answered = change(&mut platform, one, to);
            let what = format!("round {round}, `window {to}`");
            holds(&mut platform, one, answered, &what);
            answered
        };
        // Another place and size each round, so that each is a change.
        let (x, y) = (150 + round.cast_signed(), 120);
        step(WindowChange::Move { x, y });
        let (width, height) = (320 + round, 240);
        let sized = step(WindowChange::Resize { width, height });
        assert_eq!((sized.bounds.x, sized.bounds.y), (x, y), "round {round}");
        step(WindowChange::Maximize);
        // Every other round by way of minimized, from where openbox
        // brings the window back in steps and still maximized, and only
        // for `window front`.
        if round % 2 == 1 {
            step(WindowChange::Minimize);
            let shown = step(WindowChange::Front);
            assert_eq!(shown.state, WindowState::Maximized, "round {round}");
        }
        let back = step(WindowChange::Restore);
        assert_eq!(back.bounds, sized.bounds, "round {round}");
    }
    println!(
        "RAN: 20 rounds of move, resize, maximize and restore, 10 of them through minimized \
         and back by `window front`: each answer was what the window read as {} ms later",
        LATER.as_millis()
    );
}

#[test]
#[ignore = "starts a window manager on the X display and changes two windows of its own"]
fn a_window_comes_back_from_maximized_to_the_place_it_was_moved_to() {
    let _turn = turn();
    stay_connected();
    let mut platform = platform();
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    // One of north-west gravity, as a window that names none, and one of
    // each of these, with the flag PWinGravity: openbox frames them all.
    let mut windows = vec![(shown(&own), "north-west")];
    for (number, gravity) in [
        (3, "north-east"),
        (4, "west"),
        (5, "center"),
        (9, "south-east"),
        (10, "static"),
    ] {
        let id = made(&own, 0);
        let mut hints = [0; 18];
        (hints[0], hints[17]) = (1 << 9, number);
        hint(&own, id, hints);
        done(own.conn().map_window(id));
        windows.push((id, gravity));
    }
    let _window_manager = window_manager(&mut platform);

    for (id, gravity) in windows {
        let window = WindowHandle(id.into());
        listed(&mut platform, |listed| listed.handle == window);
        let moved = change(&mut platform, window, MOVE);
        change(&mut platform, window, WindowChange::Maximize);
        let back = change(&mut platform, window, WindowChange::Restore);
        assert_eq!(back.bounds, moved.bounds, "{gravity} gravity");
        // A window manager that kept another place for the window than
        // the one it is at takes no request for that place.
        let started = Instant::now();
        let again = change(&mut platform, window, MOVE);
        assert!(started.elapsed() < PATIENCE / 2, "{gravity} gravity");
        holds(&mut platform, window, again, gravity);
        println!(
            "RAN: a window of {gravity} gravity moved to 150,120, maximized and restored came \
             back at {},{} and took the same move again",
            back.bounds.x, back.bounds.y
        );
    }
}

#[test]
#[ignore = "starts a window manager on the X display and resizes a window of its own"]
fn a_window_that_holds_its_size_is_answered_once_it_has_stopped_changing() {
    let _turn = turn();
    stay_connected();
    let mut platform = platform();
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    // The least and the most size are one (the flags PMinSize and
    // PMaxSize): the window manager gives the window no other.
    let held = made(&own, 0);
    let mut hints = [0; 18];
    hints[0] = 1 << 4 | 1 << 5;
    (hints[5], hints[6], hints[7], hints[8]) = (300, 200, 300, 200);
    hint(&own, held, hints);
    done(own.conn().map_window(held));
    let _window_manager = window_manager(&mut platform);
    let window = WindowHandle(held.into());
    listed(&mut platform, |listed| listed.handle == window);

    let started = Instant::now();
    let answered = platform.window(window, Some(RESIZE));
    let took = started.elapsed();
    let answered = answered.expect("the window is read back");
    // Not as asked, which core answers `refused` for, with what it is.
    assert!(!answered.shows(RESIZE), "{answered:?}");
    assert_eq!((answered.bounds.width, answered.bounds.height), (300, 200));
    // Far below the request time, with room for a loaded machine.
    assert!(took < PATIENCE / 4, "answered after {took:?}");
    println!(
        "RAN: a window that takes one size was asked for another and answered as it is after \
         {} ms of a request time of {} ms",
        took.as_millis(),
        PATIENCE.as_millis()
    );
}
