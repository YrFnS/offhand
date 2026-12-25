//! The line at the top of the watch window where it is too narrow for all of
//! it, and what a thumbnail is asked for.

use offhand_core::perception::Bounds;

use windows::Win32::Graphics::Gdi::{CreateCompatibleDC, DeleteDC};

use super::paint::fitting;
use super::place::{Scene, counted, lines};

#[test]
fn a_long_name_takes_the_room_of_the_words_before_it() {
    let mut scene = Scene {
        app: Some("Contoso Ledger".to_owned()),
        programs: 1,
        outside: 2,
        ..Scene::default()
    };
    assert_eq!(
        lines(&scene),
        [
            "offhand: the agent's desktop: 2 windows off screen, \"Contoso Ledger\"",
            "offhand: 2 windows off screen, \"Contoso Ledger\"",
            "offhand: \"Contoso Ledger\"",
        ]
    );
    // Which of several agents it is stays, however narrow the window.
    scene.place = 2;
    let [full, short, least] = lines(&scene);
    assert!(full.starts_with("offhand: agent 3's desktop: 2 windows"));
    assert!(short.starts_with("offhand, agent 3: 2 windows"));
    assert_eq!(least, "offhand, agent 3: \"Contoso Ledger\"");
}

#[test]
fn a_line_with_no_name_keeps_what_it_counts() {
    let scene = Scene {
        programs: 1,
        outside: 2,
        ..Scene::default()
    };
    let [_, short, least] = lines(&scene);
    assert_eq!(short, "offhand: 1 program, 2 windows off screen");
    assert_eq!(least, short);
}

#[test]
fn a_part_is_counted_from_where_the_thumbnail_starts() {
    // A window with a border of 7 pixels at the left, the right and the
    // bottom, whose right half is off the screen.
    let frame = Bounds {
        x: 107,
        y: 50,
        width: 800,
        height: 600,
    };
    let (cut, inset) = ([7, 0, 407, 600], (7, 0));
    // The source is the whole window: counted from its own corner.
    assert_eq!(counted(cut, (frame, inset), (814, 607)), cut);
    // The source is the frame alone: counted from the corner of that.
    let from_frame = counted(cut, (frame, inset), (800, 600));
    assert_eq!(from_frame, [0, 0, 400, 600]);
}

#[test]
fn the_fullest_line_that_fits_is_painted() {
    // SAFETY: no context to be compatible with asks for one like the screen's.
    let dc = unsafe { CreateCompatibleDC(None) };
    let painted = |room| {
        let lines = ["a long line of words", "a shorter line", "short"];
        let line = fitting(dc, lines.map(str::to_owned), room);
        String::from_utf16(&line).expect("one of the lines")
    };
    assert_eq!(painted(10_000), "a long line of words");
    assert_eq!(painted(0), "short");
    let widths = (0..400).filter(|room| painted(*room) == "a shorter line");
    assert!(widths.count() > 0, "the line between them is never painted");
    // SAFETY: the context was made above and goes once.
    _ = unsafe { DeleteDC(dc) };
}
