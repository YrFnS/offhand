//! The question to the person at the machine, on the real desktop. Ignored
//! by default; run by hand with
//! `cargo test -p offhand-windows --test dialog -- --ignored --nocapture`.
//!
//! Each test shows offhand's question, a small window above the others,
//! for a few seconds, most beside a Character Map of their own (see
//! `common`), one from a second copy of this test program. Nothing here
//! answers it: a test looks at it with calls that only read, and waits. One
//! test moves the pointer and clicks OK with the input offhand posts, which
//! is no answer either. What a program can post or send to the window is
//! beside the code, in `dialog::shown_tests` and `dialog::held_tests`.
//!
//! The question takes neither the front nor the keyboard, so each test
//! says what was in front before, during and after it.

#![cfg(windows)]

mod common;
mod dialog_look;

use std::process::{Command, Stdio};
use std::thread::{self, sleep};
use std::time::{Duration, Instant};

use common::{CharacterMap, FIELD, act, desktop, find, in_front, read, start, wait_for};
use dialog_look::{foreground, middle, place, shows_at, the_box, watch};
use offhand_core::actions::Button;
use offhand_core::error::ErrorCode;
use offhand_core::perception::Role;
use offhand_core::platform::{Answer, ElementAction, InputEvent, Platform, WindowHandle};
use offhand_windows::WindowsPlatform;
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::PtInRect;
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetDlgItem, GetWindowThreadProcessId, IDOK,
};

/// Text that would become an access key or a link if the box read markup.
const QUESTION: &str = "offhand's own test. Do nothing: this box closes by itself.\n\
                        &Yes <a href=\"https://example.com\">not a link</a>";

/// Set for the second copy of this test program that
/// `a_box_of_another_copy_of_this_program_is_out_of_reach` starts.
const OTHER_COPY: &str = "OFFHAND_TEST_OTHER_COPY";

/// Prints what is in front once the box has closed, and whether an action
/// on Character Map runs then.
fn after_the_box(
    platform: &mut WindowsPlatform,
    character_map: &CharacterMap,
    was_in_front: bool,
    before: usize,
    how: &str,
) {
    let back = in_front(platform, character_map, "acting after the box closed");
    println!(
        "MEASURED ({how}): Character Map in front before the box: {was_in_front}; after: {back}; \
         the window in front after is the one before: {}",
        foreground() == before
    );
    let root = read(platform, character_map);
    let field = find(&root, Role::TextField, FIELD);
    let set = act(
        platform,
        field,
        ElementAction::SetValue("offhand".to_owned()),
    );
    println!(
        "MEASURED ({how}): an action on Character Map after the box: {:?}",
        set.map_err(|error| error.message)
    );
}

#[test]
#[ignore = "shows offhand's question on the real desktop for about five seconds"]
fn with_no_answer_the_box_closes_itself_and_no_caller_reaches_it() {
    let (_alone, mut platform) = desktop();
    let character_map = start(&mut platform);
    let was_in_front = in_front(
        &mut platform,
        &character_map,
        "Character Map in front first",
    );
    let before = foreground();

    // Twice, the second time from another thread, which is how a platform
    // on a desktop of its own asks. The second box also shows that nothing
    // of the first one's deadline is left behind to close the next.
    let wait = Duration::from_secs(2);
    let elsewhere = move || {
        let platform = WindowsPlatform::new(Duration::from_secs(5));
        let mut platform = platform.expect("UI Automation starts on a desktop");
        platform.confirm(QUESTION, wait)
    };
    for round in ["first box", "second box, from another thread"] {
        // What is in front right before this box, which is to stay there.
        let before = foreground();
        let watcher = watch(QUESTION);
        let started = Instant::now();
        let answer = if round == "first box" {
            platform.confirm(QUESTION, wait)
        } else {
            let asking = thread::spawn(elsewhere);
            asking.join().expect("the asking thread ends")
        };
        let waited = started.elapsed();
        let seen = watcher.join().expect("the watcher looks at the box");

        assert_eq!(answer, Ok(Answer::TimedOut), "{round}");
        println!("{round}: closed itself after {} ms", waited.as_millis());
        assert!(waited > Duration::from_millis(1800), "{round}: {waited:?}");
        assert!(waited < Duration::from_secs(4), "{round}: {waited:?}");
        assert!(the_box().is_none(), "{round}: nothing is left on screen");

        assert!(seen.ours, "{round}: the box is a window of this process");
        assert!(!seen.listed, "{round}: windows() leaves it out");
        assert_eq!(seen.snapshot, Some(ErrorCode::Refused), "{round}");
        assert_eq!(seen.focused, Some(ErrorCode::Refused), "{round}");
        assert!(!seen.in_front, "{round}: it did not take the front");
        assert_eq!(seen.front, before, "{round}: the window in front stayed");
        assert!(seen.topmost, "{round}: it is marked as above the others");
        assert!(seen.above_front, "{round}: it is above the window in front");
        assert!(seen.shows, "{round}: at its middle it is what shows");
        assert_eq!(foreground(), before, "{round}: the front is as it was");
        assert!(seen.plain, "{round}: it shows the text as it is");
        println!("{round}: the buttons read {:?}", seen.buttons);
        let no_access_key = |label: &String| !label.is_empty() && !label.contains('&');
        assert!(seen.buttons.iter().all(no_access_key), "no letter answers");
        println!(
            "RAN ({round}, nobody clicked): Character Map in front before: {was_in_front}; the \
             window in front before, during and after: {before:#x}, {:#x}, {:#x}; the question \
             came to the front: {}; marked as above the others: {}; above the window in \
             front: {}; what shows at its middle: {}; it answered {answer:?} after {} ms",
            seen.front,
            foreground(),
            seen.in_front,
            seen.topmost,
            seen.above_front,
            seen.shows,
            waited.as_millis()
        );
    }
    after_the_box(
        &mut platform,
        &character_map,
        was_in_front,
        before,
        "no answer",
    );
}

#[test]
#[ignore = "waits for a person to click OK in offhand's question on the real desktop"]
fn a_person_says_yes() {
    // A person who means to answer gives themselves time:
    // `OFFHAND_PERSON_SECONDS=60`. Left alone, the box is gone in 3 s.
    let seconds = std::env::var("OFFHAND_PERSON_SECONDS")
        .ok()
        .and_then(|seconds| seconds.parse().ok())
        .unwrap_or(3);
    let (_alone, mut platform) = desktop();
    let character_map = start(&mut platform);
    let was_in_front = in_front(
        &mut platform,
        &character_map,
        "Character Map in front first",
    );
    let before = foreground();

    println!(
        "PERSON NEEDED: click OK in offhand's question, the small window above the others, \
         with the mouse and within {seconds} s. No key answers it."
    );
    let question = "offhand's own test. Click OK, with the mouse, to let it write the word \
                    \"offhand\" into Character Map's text field.";
    match platform.confirm(question, Duration::from_secs(seconds)) {
        Ok(Answer::Yes) => {
            after_the_box(&mut platform, &character_map, was_in_front, before, "a yes");
        }
        Ok(Answer::No) => println!("NOT VERIFIED: the person said no"),
        Ok(Answer::TimedOut) => println!("NOT VERIFIED: nobody answered within {seconds} s"),
        Err(error) => panic!("the question could not be shown: {error}"),
    }
    assert!(the_box().is_none(), "nothing is left on screen");
}

/// What offhand posts is injected input, as is the click UI Automation makes
/// for a press. The pointer goes to the middle of OK and the left button
/// down and up there, after the time in which a press is ignored anyway.
/// Then the pointer goes back to where it was.
#[test]
#[ignore = "shows offhand's question on the real desktop and clicks its OK with posted input"]
fn a_click_that_offhand_posts_on_ok_is_no_answer() {
    let (_alone, mut platform) = desktop();
    let wait = Duration::from_secs(4);
    let clicking = thread::spawn(move || {
        let found = wait_for(the_box).expect("the box opens");
        sleep(Duration::from_secs(1));
        let poster = WindowsPlatform::new(Duration::from_secs(5));
        let mut poster = poster.expect("UI Automation starts on a desktop");
        // SAFETY: a handle that names no window makes the call fail.
        let ok = unsafe { GetDlgItem(Some(found), IDOK.0) }.expect("the box has OK");
        let ok = place(ok);
        let POINT { x, y } = middle(ok);
        let mut post = |event| {
            poster.input(&event).expect("offhand posts it");
            sleep(Duration::from_millis(100));
        };
        let (mut home, mut pointer) = (POINT::default(), POINT::default());
        // SAFETY: the pointer is to `home`, which the call fills.
        unsafe { GetCursorPos(&raw mut home) }.expect("the pointer is somewhere");
        post(InputEvent::PointerMove { x, y });
        // SAFETY: the pointers are to locals: the first call fills
        // `pointer`, and the second reads `ok`.
        let on_ok = unsafe {
            GetCursorPos(&raw mut pointer).expect("the pointer is somewhere");
            PtInRect(&raw const ok, pointer).as_bool()
        };
        let on_the_box = shows_at(pointer) == found;
        // A click is posted only where it lands on the question.
        if on_ok && on_the_box {
            post(InputEvent::ButtonDown(Button::Left));
            post(InputEvent::ButtonUp(Button::Left));
        }
        sleep(Duration::from_millis(300));
        let stayed = the_box() == Some(found);
        post(InputEvent::PointerMove {
            x: home.x,
            y: home.y,
        });
        ((x, y), on_ok, on_the_box, stayed)
    });
    let started = Instant::now();
    let answer = platform.confirm(QUESTION, wait);
    let waited = started.elapsed();
    let (aimed, on_ok, on_the_box, stayed) = clicking.join().expect("the clicking thread ends");

    assert!(on_ok, "the pointer went to OK");
    assert!(on_the_box, "the question is what showed under the pointer");
    assert!(stayed, "the question stayed after the click");
    assert_eq!(answer, Ok(Answer::TimedOut), "a posted click is no answer");
    assert!(waited > Duration::from_millis(3800), "{waited:?}");
    assert!(the_box().is_none(), "nothing is left on screen");
    println!(
        "RAN: offhand moved the pointer to {aimed:?}, the middle of OK, and clicked; the \
         pointer was on OK: {on_ok}; the question showed there: {on_the_box}; it stayed and \
         answered {answer:?} after {} ms",
        waited.as_millis()
    );
}

/// One caller may run two offhands, and neither may answer the other's
/// question. Here the two are two copies of this test program: a window is
/// offhand's when its program has the file name of the one that asks.
#[test]
#[ignore = "shows offhand's question on the real desktop, from a second copy of this test program"]
fn a_box_of_another_copy_of_this_program_is_out_of_reach() {
    let (_alone, mut platform) = desktop();
    let this_program = std::env::current_exe().expect("a test program knows its own path");
    let mut copy = Command::new(this_program)
        .args(["--ignored", "--exact", "the_other_copy_shows_its_box"])
        .env(OTHER_COPY, "1")
        .stdout(Stdio::null())
        .spawn()
        .expect("a test program can start a copy of itself");

    let found = wait_for(the_box).expect("the other copy's box opens");
    let mut process = 0_u32;
    // SAFETY: the pointer is to `process`, which the call fills.
    unsafe { GetWindowThreadProcessId(found, Some(&raw mut process)) };
    assert_eq!(process, copy.id(), "the box is the other copy's, not ours");

    let handle = WindowHandle(found.0 as usize as u64);
    let listed = platform.windows().expect("the open windows can be listed");
    assert!(listed.iter().all(|window| window.handle != handle));
    let refused = Some(ErrorCode::Refused);
    assert_eq!(platform.snapshot(handle).err().map(|e| e.code), refused);
    assert_eq!(platform.focused(handle).err().map(|e| e.code), refused);

    // Nobody answers, so the other copy's box closes itself and it ends.
    let ended = copy.wait().expect("the other copy ends");
    assert!(ended.success(), "the other copy saw its box time out");
    assert!(the_box().is_none(), "nothing is left on screen");
}

#[test]
#[ignore = "the other copy's half of the test above; alone it does nothing"]
fn the_other_copy_shows_its_box() {
    if std::env::var_os(OTHER_COPY).is_none() {
        return;
    }
    let (_alone, mut platform) = desktop();
    let answer = platform.confirm(QUESTION, Duration::from_secs(3));
    assert_eq!(answer, Ok(Answer::TimedOut));
}
