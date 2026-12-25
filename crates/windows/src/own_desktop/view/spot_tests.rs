//! The places of the watch windows of several servers: where each is, and
//! who has which.

use std::sync::{Barrier, mpsc};
use std::thread;

use offhand_core::config::{Corner, Watch};
use offhand_core::perception::Bounds;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::CreateEventW;
use windows::core::HSTRING;

use super::place::{Scene, layout, lines};
use super::spot::{Places, Spot};

const CORNERS: [Corner; 4] = [
    Corner::TopLeft,
    Corner::TopRight,
    Corner::BottomLeft,
    Corner::BottomRight,
];

const fn work(width: u32, height: u32) -> Bounds {
    Bounds {
        // A taskbar on the left, so that nothing counts from 0,0.
        x: 60,
        y: 10,
        width,
        height,
    }
}

fn watch(corner: Corner, side_pixels: u32) -> Watch {
    Watch {
        corner,
        side_pixels,
        ..Watch::default()
    }
}

/// The places of a display that no other test and no server has a name of.
fn places(test: &str, work: Bounds, dpi: u32, watch: &Watch) -> Places {
    let mut places = Places::new(work, dpi, watch);
    let process = std::process::id();
    places.display = format!("{}-{test}-{process}", places.display);
    places
}

/// The watch window in place `number`, as large as it can become.
fn window(places: &Places, number: u32, work: Bounds, dpi: u32, watch: &Watch) -> Bounds {
    let huge = Bounds {
        x: 0,
        y: 0,
        width: 9000,
        height: 9000,
    };
    let laid = layout(&[(1, huge)], work, dpi, watch);
    places.moved(laid.window, number)
}

fn ends(one: Bounds) -> (i32, i32) {
    (one.x + one.width as i32, one.y + one.height as i32)
}

fn over(one: Bounds, other: Bounds) -> bool {
    let ((right, bottom), (to_right, to_bottom)) = (ends(one), ends(other));
    one.x < to_right && other.x < right && one.y < to_bottom && other.y < bottom
}

fn inside(one: Bounds, work: Bounds) -> bool {
    let ((right, bottom), (to_right, to_bottom)) = (ends(one), ends(work));
    one.x >= work.x && one.y >= work.y && right <= to_right && bottom <= to_bottom
}

#[test]
fn up_to_twelve_windows_are_on_the_display_and_apart_while_there_is_room() {
    for (area, dpi, room) in [
        (work(1920, 1080), 96, 10),
        (work(1280, 720), 96, 3),
        // The same displays with a taskbar, and larger ones that are scaled.
        (work(1920, 1032), 96, 10),
        (work(1280, 672), 96, 3),
        (work(2560, 1380), 120, 10),
        (work(3840, 2088), 144, 18),
        (work(3840, 2064), 192, 10),
    ] {
        for corner in CORNERS {
            let watch = watch(corner, 360);
            let named = format!("{corner:?}");
            let places = places(&named, area, dpi, &watch);
            assert_eq!(places.count(), room, "{area:?} {corner:?}");
            let mut spots: Vec<Spot> = (0..12).map(|_| Spot::default()).collect();
            let numbers: Vec<u32> = spots.iter_mut().map(|s| s.settle(&places)).collect();
            // In their order, and in the corner once there is no room.
            let order = (0..12).map(|at| if at < room { at } else { 0 });
            assert_eq!(numbers, order.collect::<Vec<u32>>());
            let at = |number| window(&places, number, area, dpi, &watch);
            let windows: Vec<Bounds> = numbers.into_iter().map(at).collect();
            for (index, one) in windows.iter().enumerate() {
                assert!(inside(*one, area), "{one:?} on {area:?}");
                let before = &windows[..index.min(room as usize)];
                let covered = before.iter().any(|other| over(*one, *other));
                assert_eq!(covered, index >= room as usize, "{corner:?} {index}");
            }
        }
    }
}

#[test]
fn a_window_that_is_not_in_the_first_place_says_which_it_is_in() {
    let said = |place| {
        let [full, ..] = lines(&Scene {
            place,
            ..Scene::default()
        });
        full
    };
    assert_eq!(said(0), "offhand: the agent's desktop: nothing is open");
    assert_eq!(said(1), "offhand: agent 2's desktop: nothing is open");
    assert_eq!(said(11), "offhand: agent 12's desktop: nothing is open");
}

#[test]
fn the_first_is_in_the_corner_and_the_next_are_beside_it_along_the_side() {
    let area = work(1920, 1080);
    let watch = watch(Corner::BottomRight, 360);
    let places = places("beside", area, 96, &watch);
    let at = |number| ends(window(&places, number, area, 96, &watch));
    let (right, bottom) = (60 + 1920 - 16, 10 + 1080 - 16);
    assert_eq!(at(0), (right, bottom));
    // Above it, and then at the bottom of the next column.
    assert_eq!(at(1), (right, bottom - 386));
    assert_eq!(at(2), (right - 380, bottom));
}

#[test]
fn servers_of_other_corners_and_sizes_keep_apart_too() {
    let area = work(1920, 1080);
    let each = [
        watch(Corner::BottomRight, 360),
        watch(Corner::TopRight, 360),
        watch(Corner::TopRight, 480),
        watch(Corner::BottomLeft, 240),
        watch(Corner::TopLeft, 700),
        watch(Corner::BottomRight, 200),
    ];
    let mut held = Vec::new();
    let mut windows: Vec<Bounds> = Vec::new();
    for watch in &each {
        let places = places("mixed", area, 96, watch);
        let mut spot = Spot::default();
        let number = spot.settle(&places);
        let one = window(&places, number, area, 96, watch);
        assert!(inside(one, area), "{one:?}");
        let covered = windows.iter().find(|other| over(one, **other));
        assert_eq!(covered, None, "{one:?} of {watch:?}");
        windows.push(one);
        held.push(spot);
    }
}

#[test]
fn a_place_is_kept_until_its_window_goes_and_is_then_the_next_ones() {
    let area = work(1280, 720);
    let places = places("kept", area, 96, &Watch::default());
    let [mut one, mut two, mut three, mut four] = [(); 4].map(|()| Spot::default());
    let numbers = [&mut one, &mut two, &mut three].map(|spot| spot.settle(&places));
    assert_eq!(numbers, [0, 1, 2]);
    // No place is left: over the first, and still so at the next look.
    assert_eq!((four.settle(&places), four.settle(&places)), (0, 0));
    drop(two);
    // Nobody who has a place moves; the one that has none takes it.
    assert_eq!((one.settle(&places), three.settle(&places)), (0, 2));
    assert_eq!(four.settle(&places), 1);
    drop(one);
    assert_eq!((three.settle(&places), four.settle(&places)), (2, 1));
    assert_eq!(Spot::default().settle(&places), 0);
}

#[test]
fn servers_that_look_at_the_same_moment_get_a_place_each() {
    let (all, barrier) = (10_u32, Barrier::new(10));
    let (say, said) = mpsc::channel();
    thread::scope(|scope| {
        for _ in 0..all {
            let (say, barrier) = (say.clone(), &barrier);
            scope.spawn(move || {
                let places = places("race", work(1920, 1080), 96, &Watch::default());
                let mut spot = Spot::default();
                barrier.wait();
                say.send(spot.settle(&places)).expect("it is listened for");
                // Nobody leaves before everybody has a place.
                barrier.wait();
            });
        }
    });
    let mut numbers: Vec<u32> = said.iter().take(10).collect();
    numbers.sort_unstable();
    assert_eq!(numbers, (0..all).collect::<Vec<u32>>());
}

#[test]
fn a_display_that_changes_leaves_each_its_number() {
    let watch = Watch::default();
    let on = |area| places("changes", area, 96, &watch);
    let (large, small) = (on(work(1920, 1080)), on(work(1280, 720)));
    let mut spots = [(); 3].map(|()| Spot::default());
    let numbers = |spots: &mut [Spot; 3], places: &Places| {
        // The last one looks first.
        let mut numbers: Vec<u32> = spots.iter_mut().rev().map(|s| s.settle(places)).collect();
        numbers.reverse();
        numbers
    };
    let first: Vec<u32> = spots.iter_mut().map(|s| s.settle(&large)).collect();
    assert_eq!(first, [0, 1, 2]);
    assert_eq!(numbers(&mut spots, &small), [0, 1, 2]);
    assert_eq!(numbers(&mut spots, &large), [0, 1, 2]);
}

#[test]
fn a_name_another_program_has_costs_a_place_and_no_names_at_all_only_the_places() {
    let watch = watch(Corner::TopLeft, 360);
    let mut places = places("theirs", work(1920, 1080), 96, &watch);
    // An object of another kind, by the name of a square of the first place.
    let name = HSTRING::from(format!("Local\\{}-0-0", places.display));
    // SAFETY: the name ends in a zero and outlives the call, which is
    // given no security attributes, as it allows.
    let theirs = unsafe { CreateEventW(None, false, false, &name) }.expect("an event is made");
    assert_eq!(Spot::default().settle(&places), 1);
    // SAFETY: the handle came from the call above and is closed once.
    unsafe { CloseHandle(theirs) }.expect("the event is closed");
    assert_eq!(Spot::default().settle(&places), 0);

    // Windows makes no object of a name with a folder that is not there.
    places.display = "no such folder\\offhand".to_owned();
    let mut spot = Spot::default();
    assert_eq!((spot.settle(&places), spot.settle(&places)), (0, 0));
}
