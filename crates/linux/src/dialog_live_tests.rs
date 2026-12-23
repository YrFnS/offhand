//! The question window on a real X server, with and without a window
//! manager. Ignored by default; `platform_tests` says how to run them. Under
//! a virtual server only XTEST and `SendEvent` can click, which are the two
//! ways that must not answer, so no test here says yes: what a person's
//! click does is `crates/linux/tests/dialog.rs`. They post input to the
//! virtual server only, and need `openbox`.

use std::thread::sleep;
use std::time::Duration;

use offhand_core::platform::{Answer, CaptureTarget, Platform, WindowHandle};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ClientMessageEvent, ConnectionExt as _, EventMask, Window as Id};

use crate::LinuxPlatform;
use crate::capture_tests::done;
use crate::dialog_arabic;
use crate::dialog_font::Face;
use crate::dialog_live_support::{
    Asked, Wm, ask, dialog, focus, ink, placed, reach, sent_click, top, typing_window, unmanaged,
    xtest_click,
};
use crate::dialog_paint::{BUTTON_HEIGHT, PAD, buttons};
use crate::dialog_text::units;
use crate::platform_tests::{PATIENCE, turn, wait_for};

const DIALOG_TITLE: &str = "offhand: a question for you";
const QUESTION: &str = "HELLO\nWORLD";

/// The first of the deadline answers: nobody answered, so nobody said yes.
fn timed_out(done: Asked, wait: Duration) {
    let (answer, took) = done.join().expect("the question ends");
    assert!(matches!(answer, Ok(Answer::TimedOut)), "{answer:?}");
    // It never ends before the deadline, and not much after: a look every
    // 10 ms, a round trip and the window's clean-up. 400 ms is for a slow
    // machine.
    assert!(
        took >= wait && took < wait + Duration::from_millis(400),
        "{took:?} for {wait:?}"
    );
    println!("RAN: a question of {wait:?} ended with no answer after {took:?}");
}

#[test]
#[ignore = "starts a window manager and a question window on the X display"]
fn the_question_is_drawn_above_a_window_that_keeps_the_keyboard() {
    let _turn = turn();
    let own = reach();
    let _wm = Wm::start(&own);
    let second = typing_window(&own);
    let wait = Duration::from_millis(2500);
    let asked = ask(QUESTION, wait);
    let window = wait_for(|| dialog(&own)).expect("the question window opens");
    let (x, y, width, height) = placed(&own, window);
    let rows = ink(&own, window);
    // The window is on the screen, large enough for its text and buttons.
    let screen = &own.conn().setup().roots[0];
    assert!(x >= 0 && y >= 0, "{x},{y}");
    assert!(
        x + width <= screen.width_in_pixels.into() && y + height <= screen.height_in_pixels.into()
    );
    // Two lines of capitals are two runs of dark rows above the buttons.
    let [no, yes] = buttons(width, height);
    let text_rows: Vec<bool> = rows[3..usize::try_from(no.y).expect("a row")]
        .iter()
        .map(|row| row[3..row.len() - 3].iter().any(|dark| *dark))
        .collect();
    let runs = text_rows
        .windows(2)
        .filter(|pair| !pair[0] && pair[1])
        .count()
        + usize::from(text_rows[0]);
    assert_eq!(runs, 2, "two drawn lines: {text_rows:?}");
    // Each button has its frame and a label inside it.
    for rect in [no, yes] {
        let inside = |row: &Vec<bool>| {
            row[usize::try_from(rect.x + 6).expect("a column")
                ..usize::try_from(rect.x + rect.width - 6).expect("a column")]
                .iter()
                .any(|dark| *dark)
        };
        let from = usize::try_from(rect.y + 6).expect("a row");
        let to = usize::try_from(rect.y + BUTTON_HEIGHT - 6).expect("a row");
        assert!(rows[from..to].iter().any(inside), "a label in {rect:?}");
    }
    // Above the other window, which still has the keyboard.
    let tree = own
        .conn()
        .query_tree(own.root)
        .expect("a request")
        .reply()
        .expect("an answer");
    let place = |id: Id| {
        tree.children
            .iter()
            .position(|child| *child == top(&own, id))
    };
    assert!(place(window) > place(second), "{:?}", tree.children);
    assert_eq!(focus(&own), second, "the keyboard stays");
    // Not listed, so no handle names it: nothing reads, captures or aims
    // at it, while a window beside it is listed.
    let mut caller = wait_for(|| LinuxPlatform::new(PATIENCE).ok()).expect("a platform");
    let listed = caller.windows().expect("the windows list");
    assert!(
        listed.iter().all(|one| one.title != DIALOG_TITLE),
        "{listed:?}"
    );
    assert!(
        listed.iter().any(|one| one.handle.0 == u64::from(second)),
        "the other window is listed"
    );
    let handle = WindowHandle(u64::from(window));
    assert!(caller.capture(CaptureTarget::Window(handle)).is_err());
    assert!(caller.snapshot(handle).is_err());
    println!(
        "RAN: the question window at {x},{y} {width}x{height} with 2 drawn lines, above a window that kept the keyboard"
    );
    timed_out(asked, wait);
    assert_eq!(focus(&own), second, "and after");
    assert!(dialog(&own).is_none(), "nothing stays on the server");
}

#[test]
#[ignore = "starts a window manager and a question window on the X display, and posts XTEST input"]
fn a_click_of_xtest_or_sendevent_is_no_answer_yes_or_no() {
    let _turn = turn();
    let own = reach();
    let _wm = Wm::start(&own);
    let wait = Duration::from_millis(2500);
    let asked = ask(QUESTION, wait);
    let window = wait_for(|| dialog(&own)).expect("the question window opens");
    ink(&own, window);
    for button in [1, 0] {
        xtest_click(&own, window, button);
        sent_click(&own, window, button);
        sleep(Duration::from_millis(100));
    }
    assert!(
        dialog(&own).is_some(),
        "the question is still up after four clicks"
    );
    timed_out(asked, wait);
    println!("RAN: XTEST and SendEvent clicks on Yes and on No: no answer, the deadline came");
}

#[test]
#[ignore = "starts a window manager and a question window on the X display"]
fn the_window_managers_close_is_a_no_and_a_deadline_is_a_deadline() {
    let _turn = turn();
    let own = reach();
    let _wm = Wm::start(&own);
    let wait = Duration::from_secs(20);
    let asked = ask(QUESTION, wait);
    let window = wait_for(|| dialog(&own)).expect("the question window opens");
    ink(&own, window);
    // What a close button of the window manager sends, through the
    // window manager: EWMH's request to close.
    let close = own
        .conn()
        .intern_atom(false, b"_NET_CLOSE_WINDOW")
        .expect("a request");
    let message = ClientMessageEvent::new(
        32,
        window,
        close.reply().expect("an answer").atom,
        [0, 1, 0, 0, 0],
    );
    let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
    done(own.conn().send_event(false, own.root, mask, message));
    let (answer, took) = asked.join().expect("the question ends");
    assert!(matches!(answer, Ok(Answer::No)), "{answer:?}");
    assert!(took < Duration::from_secs(5), "{took:?}");
    assert!(dialog(&own).is_none(), "nothing stays on the server");
    println!("RAN: the window manager's close request answers No after {took:?}");
}

#[test]
#[ignore = "starts a question window on the X display with no window manager"]
fn with_no_window_manager_the_window_opens_and_times_out() {
    let _turn = turn();
    let own = reach();
    unmanaged(&own);
    let wait = Duration::from_millis(1500);
    let asked = ask(QUESTION, wait);
    let window = wait_for(|| dialog(&own)).expect("the question window opens");
    assert!(ink(&own, window).iter().flatten().any(|dark| *dark));
    xtest_click(&own, window, 1);
    timed_out(asked, wait);
    println!(
        "RAN: with no window manager the window opened, an XTEST click on Yes did nothing, the deadline answered"
    );
}

#[test]
#[ignore = "starts a question window on the X display with no window manager"]
fn what_the_font_lacks_is_drawn_as_an_escape_and_no_control_character_is_sent() {
    let _turn = turn();
    let own = reach();
    unmanaged(&own);
    // Hebrew, an emoji, a right-to-left override, a control character and
    // a tab, with plain letters at both ends.
    let question = "ab \u{5d0}\u{1F600}\u{202E}\u{7}\tz";
    let wait = Duration::from_millis(2500);
    let asked = ask(question, wait);
    let window = wait_for(|| dialog(&own)).expect("the question window opens");
    let rows = ink(&own, window);
    // What the dialog draws: the font's own table, read here as it reads it.
    let font = own.conn().generate_id().expect("an id");
    let face = Face::open(&own, font).expect("the font opens");
    let drawn = units(question, &|ch| face.covers(ch));
    let text: String = drawn[0]
        .iter()
        .filter_map(|u| char::from_u32((*u).into()))
        .collect();
    assert_eq!(text, "ab \\u{5d0}\\u{1f600}\\u{202e}\\u{7}\\u{9}z");
    assert!(
        drawn[0].iter().all(|unit| (0x20..0x7f).contains(unit)),
        "{:?}",
        drawn[0]
    );
    let across: i32 = drawn[0].iter().map(|unit| face.width(*unit)).sum();
    let (_, _, width, height) = placed(&own, window);
    assert!(across + 2 * PAD <= width, "the window holds the whole line");
    let no_top = usize::try_from(buttons(width, height)[0].y).expect("a row");
    // Inside the window's own frame.
    let last = rows[3..no_top]
        .iter()
        .filter_map(|row| row[..row.len() - 3].iter().rposition(|dark| *dark))
        .max()
        .expect("ink");
    let last = i32::try_from(last).expect("a column");
    // Nothing was dropped, nothing was blank: the ink reaches the last glyph.
    assert!(
        last >= PAD + across - face.cell() && last < PAD + across,
        "{last} in {across}"
    );
    timed_out(asked, wait);
    println!(
        "RAN: Hebrew, an emoji, an override and two control characters drawn as {across} px of \
         escapes (this server's font has U+03BB: {})",
        face.covers('\u{3bb}')
    );
}

#[test]
#[ignore = "starts a question window on the X display with no window manager"]
fn an_arabic_name_is_drawn_joined_and_from_the_right() {
    let _turn = turn();
    let own = reach();
    unmanaged(&own);
    let wait = Duration::from_millis(1500);
    let asked = ask("حذف\nab", wait);
    let window = wait_for(|| dialog(&own)).expect("the question window opens");
    let rows = ink(&own, window);
    // From the left: feh alone, thal joined to the letter before it, and
    // hah joined to the one after it, each pixel of them.
    for (glyph, left) in [0xfed1, 0xfeac, 0xfea3].into_iter().zip([0, 10, 20]) {
        let wanted = dialog_arabic::rows(glyph).expect("a glyph");
        for (row, wanted) in rows[usize::try_from(PAD).expect("a row")..]
            .iter()
            .zip(wanted)
        {
            let from = usize::try_from(PAD).expect("a column") + left;
            let seen = row[from..from + 10]
                .iter()
                .fold(0, |bits, dark| bits << 1 | u16::from(*dark));
            assert_eq!(seen << 6, wanted, "{glyph:x}");
        }
    }
    timed_out(asked, wait);
    println!("RAN: an Arabic name was drawn joined and from the right, read back from its pixels");
}
