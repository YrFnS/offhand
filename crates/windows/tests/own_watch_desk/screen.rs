//! The watch window and the edges of the screen: a desktop test, run by
//! hand like those of `own_watch`.

use std::ffi::c_void;
use std::thread::sleep;
use std::time::Duration;

use offhand_core::config::Watch;
use offhand_core::platform::Platform;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
};

use super::{Own, capturable, colours, differing, own, pictured, same, watch_window};
use crate::own_desk::probe::{front, step};
use crate::own_desk::wait_for;

/// Moves Character Map on the agent's own desktop, which the thread of a
/// test is on: no input is posted, and nothing of the person's is touched.
fn move_to(own: &Own, x: i32, y: i32) {
    let window = HWND(own.window.0 as *mut c_void);
    let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
    // SAFETY: the call takes a handle and numbers by value.
    unsafe { SetWindowPos(window, None, x, y, 0, 0, flags) }.expect("Character Map is moved");
}

/// The columns `from..to` of a picture `width` wide, from row `top` down.
fn columns(picture: &[u8], width: u32, top: u32, (from, to): (usize, usize)) -> Vec<u8> {
    let rows = picture.chunks_exact(width as usize * 3).skip(top as usize);
    rows.flat_map(|row| row[from * 3..to * 3].to_vec())
        .collect()
}

/// A picture of the watch window once what it shows has settled.
fn settled(place: offhand_core::perception::Bounds, other_than: &[u8], by: usize) -> Vec<u8> {
    let changed = wait_for(|| Some(pictured(place)).filter(|now| differing(now, other_than) > by));
    changed.expect("the watch window shows something else");
    sleep(Duration::from_millis(300));
    pictured(place)
}

#[test]
#[ignore = "shows the watch window on the real desktop for a few seconds, and lets it into pictures"]
fn a_window_over_the_edge_of_the_screen_is_drawn_in_part_and_one_off_it_not_at_all() {
    step(&format!("start; in front: {}", front()));
    let mut own = own();
    step("Character Map is on a desktop of its own");
    // Room to draw Character Map at its own size, so that a part of it is
    // drawn pixel for pixel where the whole was.
    let watch = Watch {
        side_pixels: 500,
        refresh_millis: 100,
        ..Watch::default()
    };
    let (window, first, _) = own.show(&watch);
    let listed = own.platform.windows().expect("the desktop's windows");
    let found = listed.iter().find(|listed| listed.handle == own.window);
    let at = found.expect("Character Map is listed").bounds;
    let displays = own.platform.displays().expect("the displays are listed");
    let edge = displays
        .iter()
        .map(|display| display.bounds.x + display.bounds.width as i32);
    let edge = edge.max().expect("there is a display");
    step(&format!(
        "the watch window is at {first:?}, Character Map at {at:?}, the displays are {displays:?}"
    ));

    // Moved once on the screen first: Windows gives a window another
    // program moved a frame a few pixels larger than it had, here 487 by
    // 435 for 477 by 430, and the pictures compared are both of that one.
    move_to(&own, 300, at.y);
    let moved = wait_for(|| watch_window().filter(|seen| seen.1 != first));
    step(&format!(
        "after the move to 300 the watch window is {moved:?}"
    ));
    let (_, place, ..) = moved.expect("the watch window follows the window that moved");
    let hidden = pictured(place);
    capturable(window, WDA_NONE);
    step("a picture with the watch window kept out; now one with it");
    let whole = settled(place, &hidden, (place.width * place.height / 8) as usize);
    // Over the right edge, with 200 pixels of its width left on the screen.
    step(&format!(
        "the whole window is pictured; moving to {}",
        edge - 200
    ));
    move_to(&own, edge - 200, at.y);
    let part = settled(place, &whole, 1000);
    step(&format!(
        "the part is pictured; the watch window is {:?}",
        watch_window()
    ));
    assert_eq!(
        watch_window().map(|seen| seen.1),
        Some(place),
        "as high as it was"
    );
    // Wholly off it: the watch window is its caption alone.
    move_to(&own, 30000, 30000);
    let alone = wait_for(|| watch_window().filter(|seen| seen.1.height < place.height / 4));
    step(&format!("off the screen the watch window is {alone:?}"));
    let (_, alone, ..) = alone.expect("a window that left the screen is drawn no more");
    capturable(window, WDA_EXCLUDEFROMCAPTURE);

    // What is left on the screen is drawn as it was, and not the whole
    // window pressed into that room; beside it nothing is.
    let under = |picture: &[u8], across| columns(picture, place.width, alone.height, across);
    let kept = differing(&under(&whole, (0, 150)), &under(&part, (0, 150)));
    let beside = colours(&under(&part, (260, 470)));
    let whole_there = colours(&under(&whole, (260, 470)));
    step(&format!(
        "{kept} pixels changed, {beside} colours beside the part, {whole_there} in the whole"
    ));
    assert!(kept < 50, "{kept} pixels of the part on the screen changed");
    assert!(
        colours(&under(&whole, (260, 470))) > 16,
        "the whole window was drawn there"
    );
    assert_eq!(
        beside, 1,
        "something is drawn beside the part on the screen"
    );
    println!("RAN: {place:?}; of the part on the screen {kept} pixels changed; off it, {alone:?}");
    step(&format!("end; in front: {}", front()));
    same(own.before);
}
