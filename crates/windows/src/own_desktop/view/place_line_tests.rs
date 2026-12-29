//! The line at the top of the watch window where it is too narrow for all of
//! it.

use windows::Win32::Graphics::Gdi::{CreateCompatibleDC, DeleteDC};

use super::paint::fitting;
use super::place::{Scene, lines};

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
