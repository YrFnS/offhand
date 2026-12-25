//! Pictures of the real desktop. Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test capture -- --ignored --nocapture`.
//!
//! A picture holds whatever is on screen, so the only window captured here
//! is a Character Map the test started itself, found by its process id, and
//! the only file written is a picture of that window, in the temporary
//! folder, deleted before the test ends. A display is captured to check its
//! size alone: its pixels are neither kept, written nor printed. No input
//! is posted, the clipboard is not touched, and no other window's title is
//! read or printed.

#![cfg(windows)]

use std::ffi::c_void;
use std::process::{Child, Command};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::ErrorCode;
use offhand_core::perception::Screenshot;
use offhand_core::platform::{CaptureTarget, Captured, Platform, Window};
use offhand_windows::WindowsPlatform;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowThreadProcessId, SW_SHOWMINNOACTIVE, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
    SetWindowPos, ShowWindowAsync,
};

const PATIENCE: Duration = Duration::from_secs(10);
/// Across and down, a place far outside every display.
const OFF_SCREEN: i32 = -25_000;
/// How far right and down of one Character Map the other is put.
const SHIFT: (u32, u32) = (160, 120);
/// More pixels than the frame at the right and the bottom of a window.
const FRAME: usize = 12;

/// A Character Map this test started, stopped when the test ends, however
/// it ends.
struct CharacterMap(Child);

impl Drop for CharacterMap {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

/// Asks again until `ask` answers or patience runs out.
fn wait_for<T>(mut ask: impl FnMut() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let answer = ask();
        if answer.is_some() || Instant::now() > deadline {
            return answer;
        }
        sleep(Duration::from_millis(100));
    }
}

fn hwnd(window: &Window) -> HWND {
    HWND(window.handle.0 as usize as *mut c_void)
}

/// The id of the process that made `window`.
fn process_of(window: &Window) -> u32 {
    let mut process = 0_u32;
    // SAFETY: the pointer is to `process`, which the call fills.
    unsafe { GetWindowThreadProcessId(hwnd(window), Some(&raw mut process)) };
    process
}

/// Starts a Character Map and waits for the window of that very process.
fn start(platform: &mut WindowsPlatform) -> (CharacterMap, Window) {
    let started = Command::new("charmap.exe").spawn();
    let character_map = CharacterMap(started.expect("Windows ships Character Map"));
    let id = character_map.0.id();
    let own = |platform: &mut WindowsPlatform| {
        let windows = platform.windows().expect("the open windows can be listed");
        windows.into_iter().find(|window| process_of(window) == id)
    };
    let window = wait_for(|| own(platform)).expect("Character Map opens a window");
    (character_map, window)
}

/// Where `window` is in the listing, which runs from the front to the
/// back, and the window as the listing has it now.
fn listed(platform: &mut WindowsPlatform, window: &Window) -> (usize, Window) {
    let windows = platform.windows().expect("the open windows can be listed");
    let same = |other: &Window| other.handle == window.handle;
    let place = windows.iter().position(same);
    let place = place.expect("Character Map is still listed");
    (place, windows[place].clone())
}

/// Moves a window the test started to `(x, y)`, by its handle. It is not
/// brought to the front, and what lies over what stays as it was.
fn move_to(window: &Window, x: i32, y: i32) {
    let stay = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
    // SAFETY: the call takes a handle and numbers, and no pointer.
    let moved = unsafe { SetWindowPos(hwnd(window), None, x, y, 0, 0, stay) };
    moved.expect("the test may move its own window");
}

/// The picture of `window` once it has stopped changing: a window that has
/// just opened or moved is still being drawn for a moment.
fn capture(platform: &mut WindowsPlatform, window: &Window) -> Captured {
    let mut take = || {
        sleep(Duration::from_millis(300));
        let captured = platform.capture(CaptureTarget::Window(window.handle));
        captured.expect("a window of Character Map can be captured")
    };
    let mut last = take();
    let settled = wait_for(|| {
        let next = take();
        let same = next == last;
        last = next;
        same.then_some(())
    });
    settled.expect("Character Map stops changing");
    last
}

/// The share of pixels, in percent, that two pictures of one size have in
/// common in the part right of and below `(left, top)`, without the last
/// few pixels at the right and at the bottom, where a window's frame is.
fn alike(one: &Captured, other: &Captured, (left, top): (u32, u32)) -> f64 {
    assert_eq!((one.width, one.height), (other.width, other.height));
    let (width, height) = (one.width as usize, one.height as usize);
    let (one, other) = (one.rgb.as_chunks::<3>().0, other.rgb.as_chunks::<3>().0);
    let (mut same, mut all) = (0_u32, 0_u32);
    for y in top as usize..height - FRAME {
        for x in left as usize..width - FRAME {
            same += u32::from(one[y * width + x] == other[y * width + x]);
            all += 1;
        }
    }
    f64::from(same) * 100.0 / f64::from(all)
}

#[test]
#[ignore = "starts Character Map on the real desktop and takes a picture of its window"]
fn character_map_is_captured_as_itself() {
    let mut platform = WindowsPlatform::new(Duration::from_secs(5)).unwrap();
    let (one_process, one) = start(&mut platform);
    let (two_process, two) = start(&mut platform);
    let started = Instant::now();
    platform.capture(CaptureTarget::Window(one.handle)).unwrap();
    let millis = started.elapsed().as_millis();

    // Two Character Maps open in one place, one over the other. The test
    // moves its own two windows: the one in front a little down and to the
    // right, and the one behind to a place no display shows.
    let (front, behind) = if listed(&mut platform, &one).0 < listed(&mut platform, &two).0 {
        (one, two)
    } else {
        (two, one)
    };
    let home = behind.bounds;
    move_to(&front, home.x + SHIFT.0 as i32, home.y + SHIFT.1 as i32);
    move_to(&behind, OFF_SCREEN, OFF_SCREEN);

    // What a picture holds of a window no display shows cannot have come
    // from the screen: it is the window itself.
    let alone = capture(&mut platform, &behind);
    let (_, away) = listed(&mut platform, &behind);
    assert_eq!((away.bounds.x, away.bounds.y), (OFF_SCREEN, OFF_SCREEN));
    // The picture is the part of the window that shows, pixel for point: the
    // window's rectangle without the unseen border of one that can be
    // resized, which has a few pixels at the left, the right and the bottom.
    let (shown, whole) = (alone.bounds, away.bounds);
    assert_eq!(platform.pictured(behind.handle, whole), shown);
    assert_eq!((alone.width, alone.height), (shown.width, shown.height));
    let right = whole.x + whole.width as i32 - shown.x - shown.width as i32;
    let down = whole.y + whole.height as i32 - shown.y - shown.height as i32;
    let rim = [shown.x - whole.x, shown.y - whole.y, right, down];
    println!("RAN: the rim left out at the left, the top, the right and the bottom: {rim:?}");
    assert!(rim.iter().all(|edge| (0..=16).contains(edge)), "{rim:?}");
    assert_eq!(
        alone.rgb.len(),
        alone.width as usize * alone.height as usize * 3
    );
    let (pixels, _) = alone.rgb.as_chunks::<3>();
    let flat = pixels.iter().all(|pixel| *pixel == pixels[0]);
    assert!(!flat, "the picture is one flat colour");
    println!(
        "RAN: a Character Map moved off every display is captured: {}x{} pixels, not one flat \
         colour (one capture took {millis} ms)",
        alone.width, alone.height
    );

    // Back where it was, its lower right part lies under the other
    // Character Map. If the picture were what the screen shows there, that
    // part would show the other window's title bar and upper left corner.
    move_to(&behind, home.x, home.y);
    let picture = capture(&mut platform, &behind);
    let ((front_place, front), (behind_place, behind)) = (
        listed(&mut platform, &front),
        listed(&mut platform, &behind),
    );
    assert_eq!(
        picture.bounds,
        platform.pictured(behind.handle, behind.bounds)
    );
    assert_eq!(behind.bounds, home);
    let under = front_place < behind_place
        && (front.bounds.x - home.x, front.bounds.y - home.y) == (SHIFT.0 as i32, SHIFT.1 as i32);
    let percent = alike(&picture, &alone, SHIFT);
    if under {
        println!(
            "RAN: back on screen, with the other Character Map lying over its lower right \
             part, the picture of that part has {percent:.1}% of its pixels in common with the \
             picture taken off every display"
        );
        assert!(percent > 90.0, "a covered window is not captured as itself");
    } else {
        println!(
            "NOT VERIFIED: a covered window is captured as itself: the other Character Map \
             did not stay in front of it ({percent:.1}% of pixels in common)"
        );
    }

    // The size cap, and the file, with the covered window's picture.
    let side = picture.width.max(picture.height) / 2;
    let shot = Screenshot::new(picture, side).unwrap();
    assert!(shot.scaled_down() && shot.width.max(shot.height) == side);
    let file = std::env::temp_dir().join(format!("offhand-capture-{}.png", std::process::id()));
    std::fs::write(&file, shot.to_png()).unwrap();
    let written = std::fs::read(&file);
    std::fs::remove_file(&file).unwrap();
    let written = written.unwrap();
    assert_eq!(written[..8], *b"\x89PNG\r\n\x1a\n");
    assert_eq!(
        written[16..24],
        [shot.width.to_be_bytes(), shot.height.to_be_bytes()].concat()
    );
    println!(
        "RAN: scaled down to {}x{}, written as a PNG file of {} bytes in the temporary folder, \
         read back and deleted (still there: {})",
        shot.width,
        shot.height,
        written.len(),
        file.exists()
    );

    // A minimised window shows no picture. The test minimises its own
    // window, without bringing anything to the front.
    // SAFETY: the call takes a handle and a number, and no pointer.
    _ = unsafe { ShowWindowAsync(hwnd(&behind), SW_SHOWMINNOACTIVE) };
    let target = CaptureTarget::Window(behind.handle);
    let refused = wait_for(|| platform.capture(target).err());
    let refused = refused.expect("a minimised window is not captured");
    assert_eq!(refused.code, ErrorCode::Unsupported);
    println!(
        "RAN: minimised, it is refused as unsupported: {}",
        refused.message
    );
    println!(
        "NOT VERIFIED: a window whose app keeps its content out of captures, and a window \
         whose app is really hung: the test has neither"
    );

    // Once closed, its handle names nothing.
    drop((one_process, two_process));
    let gone = wait_for(|| {
        platform
            .capture(target)
            .err()
            .filter(|error| error.code == ErrorCode::StaleRef)
    });
    assert!(gone.is_some(), "a closed window cannot be captured");
    println!("RAN: once closed, its handle is refused as stale_ref");
}

#[test]
#[ignore = "takes a picture of a whole display of the real desktop, and keeps only its size"]
fn a_display_is_captured_at_its_own_size() {
    let mut platform = WindowsPlatform::new(Duration::from_secs(5)).unwrap();
    // Only the size is looked at; the pixels are dropped here, unseen.
    let size = |captured: Captured| {
        let pixels = captured.width as usize * captured.height as usize;
        assert_eq!(captured.rgb.len(), pixels * 3);
        assert_eq!(
            (captured.bounds.width, captured.bounds.height),
            (captured.width, captured.height)
        );
        captured.bounds
    };
    let main = size(platform.capture(CaptureTarget::Display(1)).unwrap());
    assert!(main.width > 0 && main.height > 0);
    // The main display holds the point 0,0.
    assert!(main.x <= 0 && main.y <= 0);
    println!(
        "RAN: display 1 captured at {}x{} pixels, from {},{}; its pixels were not kept",
        main.width, main.height, main.x, main.y
    );

    let mut count = 1;
    while let Ok(captured) = platform.capture(CaptureTarget::Display(count + 1)) {
        size(captured);
        count += 1;
    }
    println!("RAN: this computer has {count} display(s); each was captured at its own size");
    for absent in [0, count + 1] {
        let error = platform
            .capture(CaptureTarget::Display(absent))
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::StaleRef, "{absent}");
    }
    println!(
        "RAN: display 0 and display {} are refused as stale_ref",
        count + 1
    );
}
