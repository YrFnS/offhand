//! The question to the person at the machine, on the real desktop. Ignored
//! by default; run by hand with
//! `cargo test -p offhand-windows --test dialog -- --ignored --nocapture`.
//!
//! Each test shows a message box titled "offhand" for a few seconds, most
//! beside a Character Map of their own (see `common`), one from a second
//! copy of this test program. Nothing here answers the box:
//! no input, no accessibility action and no window message goes to it. A
//! test looks at it with calls that only read, and waits.
//!
//! Taking focus runs only in the window in front, so each test prints what
//! was in front before, during and after the box.

#![cfg(windows)]

mod common;

use std::process::{Command, Stdio};
use std::thread::{self, JoinHandle, sleep};
use std::time::{Duration, Instant};

use common::{CharacterMap, FIELD, act, desktop, find, in_front, read, start, wait_for};
use offhand_core::error::ErrorCode;
use offhand_core::perception::Role;
use offhand_core::platform::{Answer, ElementAction, Platform, WindowHandle};
use offhand_windows::WindowsPlatform;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GW_CHILD, GW_HWNDNEXT, GWL_EXSTYLE, GWL_STYLE, GetDlgItem, GetForegroundWindow,
    GetWindow, GetWindowLongW, GetWindowTextW, GetWindowThreadProcessId, IDCANCEL, IDOK,
    WINDOW_LONG_PTR_INDEX, WS_EX_TOPMOST,
};
use windows::core::w;

/// `SS_NOPREFIX` of winuser.h: a text control that shows `&` as it is. Its
/// binding sits behind a feature this crate does not turn on.
const SS_NOPREFIX: u32 = 0x80;

/// Text that would become an access key or a link if the box read markup.
const QUESTION: &str = "offhand's own test. Do nothing: this box closes by itself.\n\
                        &Yes <a href=\"https://example.com\">not a link</a>";

/// Set for the second copy of this test program that
/// `a_box_of_another_copy_of_this_program_is_out_of_reach` starts.
const OTHER_COPY: &str = "OFFHAND_TEST_OTHER_COPY";

/// The message box, while one is on screen.
fn the_box() -> Option<HWND> {
    // SAFETY: both strings are literals that end in a zero.
    unsafe { FindWindowW(w!("#32770"), w!("offhand")) }.ok()
}

fn foreground() -> usize {
    // SAFETY: the call takes no argument.
    unsafe { GetForegroundWindow() }.0 as usize
}

fn text(window: HWND) -> String {
    let mut text = [0_u16; 1024];
    // SAFETY: the call writes only inside the slice it is given.
    let length = unsafe { GetWindowTextW(window, &mut text) };
    String::from_utf16_lossy(&text[..usize::try_from(length).unwrap_or(0)])
}

fn style(window: HWND, which: WINDOW_LONG_PTR_INDEX) -> u32 {
    // SAFETY: a handle that names no window makes the call return zero.
    (unsafe { GetWindowLongW(window, which) }) as u32
}

fn children(window: HWND) -> Vec<HWND> {
    let mut found = Vec::new();
    // SAFETY: a handle that names no window makes the call fail.
    let mut next = unsafe { GetWindow(window, GW_CHILD) };
    while let Ok(child) = next {
        found.push(child);
        // SAFETY: as above.
        next = unsafe { GetWindow(child, GW_HWNDNEXT) };
    }
    found
}

/// What a second thread saw of the box while the first waited in `confirm`.
struct Seen {
    /// The box is a window of this process.
    ours: bool,
    listed: bool,
    snapshot: Option<ErrorCode>,
    focused: Option<ErrorCode>,
    in_front: bool,
    topmost: bool,
    /// What the buttons say, the one that means yes first.
    buttons: [String; 2],
    /// A child shows `question` letter for letter, and `&` as it is.
    plain: bool,
}

/// Looks at the box that is about to open, through a platform of its own
/// and with calls that only read.
fn watch(question: &'static str) -> JoinHandle<Seen> {
    thread::spawn(move || {
        let found = wait_for(the_box).expect("the box opens");
        // A moment for Windows to settle which window is in front.
        sleep(Duration::from_millis(500));
        let platform = WindowsPlatform::new(Duration::from_secs(5));
        let mut platform = platform.expect("UI Automation starts on a desktop");
        let handle = WindowHandle(found.0 as usize as u64);
        let mut process = 0_u32;
        // SAFETY: the pointer is to `process`, which the call fills.
        unsafe { GetWindowThreadProcessId(found, Some(&raw mut process)) };
        let button = |id: i32| {
            // SAFETY: a handle that names no window makes the call fail.
            let button = unsafe { GetDlgItem(Some(found), id) };
            text(button.expect("the box has this button"))
        };
        let shows_it =
            |child: &HWND| text(*child) == question && style(*child, GWL_STYLE) & SS_NOPREFIX != 0;
        Seen {
            ours: process == std::process::id(),
            listed: platform
                .windows()
                .expect("the open windows can be listed")
                .iter()
                .any(|window| window.handle == handle),
            snapshot: platform.snapshot(handle).err().map(|error| error.code),
            focused: platform.focused(handle).err().map(|error| error.code),
            in_front: foreground() == found.0 as usize,
            topmost: style(found, GWL_EXSTYLE) & WS_EX_TOPMOST.0 != 0,
            buttons: [button(IDOK.0), button(IDCANCEL.0)],
            plain: children(found).iter().any(shows_it),
        }
    })
}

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
#[ignore = "shows a message box on the real desktop for about three seconds"]
fn with_no_answer_the_box_closes_itself_and_no_caller_reaches_it() {
    let (_alone, mut platform) = desktop();
    let character_map = start(&mut platform);
    let was_in_front = in_front(
        &mut platform,
        &character_map,
        "Character Map in front first",
    );
    let before = foreground();

    // Twice, the second time from another thread: Windows lets a process
    // bring a window forward at some times and not at others, and both
    // cases are worth seeing. The second box also shows that the first
    // one's deadline is not left behind to close the next box as it opens.
    let wait = Duration::from_secs(2);
    let elsewhere = move || {
        let platform = WindowsPlatform::new(Duration::from_secs(5));
        let mut platform = platform.expect("UI Automation starts on a desktop");
        platform.confirm(QUESTION, wait)
    };
    for round in ["first box", "second box, from another thread"] {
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
        // What was asked for is there whenever Windows let the box forward.
        assert!(seen.topmost || !seen.in_front, "{round}: it is topmost");
        assert!(seen.plain, "{round}: it shows the text as it is");
        println!("{round}: the buttons read {:?}", seen.buttons);
        let no_access_key = |label: &String| !label.is_empty() && !label.contains('&');
        assert!(seen.buttons.iter().all(no_access_key), "no letter answers");
        println!(
            "MEASURED ({round}, no answer): the box came to the front: {}; it is topmost, \
             shown above the window in front: {}; the window in front after it closed is the \
             one before: {}",
            seen.in_front,
            seen.topmost,
            foreground() == before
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
#[ignore = "waits for a person to click OK in a message box on the real desktop"]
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

    println!("PERSON NEEDED: click OK in the box titled \"offhand\", within {seconds} s.");
    let question = "offhand's own test. Click OK, with the mouse, to let it write the word \
                    \"offhand\" into Character Map's text field.";
    match platform.confirm(question, Duration::from_secs(seconds)) {
        Ok(Answer::Yes) => {
            after_the_box(&mut platform, &character_map, was_in_front, before, "a yes");
        }
        Ok(Answer::No) => println!("NOT VERIFIED: the person said no"),
        Ok(Answer::TimedOut) => println!("NOT VERIFIED: nobody answered within {seconds} s"),
        Err(error) => panic!("the box could not be shown: {error}"),
    }
    assert!(the_box().is_none(), "nothing is left on screen");
}

/// One caller may run two offhands, and neither may answer the other's
/// question. Here the two are two copies of this test program: a window is
/// offhand's when its program has the file name of the one that asks.
#[test]
#[ignore = "shows a message box on the real desktop, from a second copy of this test program"]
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
