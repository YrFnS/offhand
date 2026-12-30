//! `set`, `type` and `key` lines of a session for the text fields of a
//! WinUI 3 window, on a desktop of offhand's own: which of them the fields
//! take, and what the others are stopped with. Ignored by default; run by
//! hand with
//! `cargo test -p offhand-windows --test own_winui_lines -- --ignored --nocapture`.
//!
//! It measures, and holds offhand to no answer: no WinUI field had been run
//! there, and what is refused is refused by a rule and not by a run. Each
//! line that starts `MEASURED:` says what one of the three was answered with
//! and what the two fields held after it. `NOT VERIFIED` stands where no
//! stand-in was built or shown, with what the build or Windows said of it.
//!
//! The window is one of a stand-in that the .NET SDK builds here from the
//! Windows App SDK (`own_winui`), in a job that ends with the test. Nothing
//! of it comes to the person's desktop.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
mod own_input_person;
#[allow(dead_code)]
mod own_mouse_desk;
mod own_winui;

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::platform::WindowHandle;
use own_browser_edge::{Job, start};
use own_desk::{desktops, wait_for};
use own_mouse_desk::{Desk, own_platform};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CHAR};

const NOT_RUN: &str = "NOT VERIFIED: set, type and key on a text field of a WinUI window";

/// What the field First holds and what Second holds.
type Held = (String, String);

fn held(desk: &mut Desk) -> Held {
    desk.observe();
    let value = |name| desk.element(name).value.clone().unwrap_or_default();
    (value("First"), value("Second"))
}

/// What the fields hold, and what the stand-in says happened to it.
fn told(desk: &Desk, (first, second): &Held) -> String {
    let told = desk.told();
    format!("First holds {first:?}, Second holds {second:?}; the window tells{told:?}")
}

/// Runs `lines` and prints what they were answered with and what the fields
/// hold after them. `wanted` makes of what they held before what they hold
/// when the lines did what they say.
fn measured(desk: &mut Desk, what: &str, lines: &str, wanted: impl Fn(&mut Held)) {
    let before = held(desk);
    let mut should = before.clone();
    wanted(&mut should);
    let stopped = desk.run(lines).stopped.map(|stop| {
        let (line, code) = (stop.line, stop.error.code.as_str());
        format!("stopped at line {line} with {code}: {}", stop.error)
    });
    // A posted key is queued, not answered: the window has two seconds.
    let mut now = held(desk);
    for _ in 0..20 {
        if now == should || stopped.is_some() {
            break;
        }
        sleep(Duration::from_millis(100));
        now = held(desk);
    }
    let outcome = match &stopped {
        Some(_) if now == before => "REFUSED",
        Some(_) => "REFUSED PART WAY",
        None if should == before => "NOT VERIFIED, the field held nothing that could show it",
        None if now == should => "WORKS",
        None => "DID NOT ARRIVE",
    };
    let (lines, said) = (lines.replace('\n', "; "), stopped.unwrap_or_default());
    let now = told(desk, &now);
    println!("MEASURED: {what}: {outcome}: `{lines}` {said}\n  {now}");
}

/// What offhand does not do there, for whoever decides whether it should: a
/// digit posted with none of its checks to the stand-in's window and to each
/// window inside it in turn, which says through which of them a character
/// gets to the field that has the keyboard, if through any.
fn posted_with_no_check(desk: &mut Desk, window: WindowHandle) {
    let itself = (HWND(window.0 as usize as *mut _), "the window".to_owned());
    let windows = std::iter::once(itself).chain(own_winui::inside(window));
    for (digit, (to, class)) in ('1'..='9').zip(windows) {
        // SAFETY: the call takes its arguments by value; a handle that names
        // no window makes it fail.
        let posted = unsafe { PostMessageW(Some(to), WM_CHAR, WPARAM(digit as usize), LPARAM(1)) };
        sleep(Duration::from_millis(500));
        let now = held(desk);
        let now = told(desk, &now);
        println!(
            "MEASURED: no check of offhand's, {digit:?} posted to {class:?}: {posted:?}\n  {now}"
        );
    }
}

#[test]
#[ignore = "makes a desktop of its own, builds a WinUI 3 app with the .NET SDK and starts it there"]
fn set_type_and_key_on_a_winui_field_work_or_say_why_not() {
    let program = match own_winui::built() {
        Ok(program) => program,
        Err(why) => {
            println!("{NOT_RUN}: {why}");
            return;
        }
    };
    let mut platform = own_platform();
    let desktop = platform.own_desktop().expect("it has one").to_owned();
    let job = Job::new();
    let began = Instant::now();
    let process = start(&job, &desktop, &program, "").expect("the stand-in starts");
    let Some(window) = own_winui::shown(&mut platform, process) else {
        let waited = began.elapsed();
        let why = own_winui::unshown(&mut platform, process, &program);
        println!("{NOT_RUN}: the stand-in showed no window in {waited:.0?}: {why}");
        return;
    };
    let took = began.elapsed();
    println!("RAN: the stand-in's window was listed {took:.2?} after its start");
    let classes: Vec<String> = own_winui::inside(window).into_iter().map(|w| w.1).collect();
    println!("RAN: the windows inside it are of the classes {classes:?}");

    let mut desk = Desk::new(platform, window);
    // A window is listed before it has drawn what is in it.
    let parts = ["\"First\"", "\"Second\"", "\"told:"];
    let whole = wait_for(|| {
        desk.observe();
        let whole = parts.iter().all(|part| desk.text.contains(part));
        whole.then_some(())
    });
    println!("RAN: the window lists:\n{}", desk.text);
    if whole.is_some() {
        measured(&mut desk, "set", "set {First} \"one\"", |held| {
            held.0 = "one".to_owned();
        });
        measured(&mut desk, "type", "focus {Second}\ntype \"two\"", |held| {
            held.1.push_str("two");
        });
        measured(
            &mut desk,
            "key, a character",
            "focus {Second}\nkey x",
            |held| {
                held.1.push('x');
            },
        );
        let ends = "focus {First}\nkey end\nkey backspace";
        measured(&mut desk, "key, by its name", ends, |held| {
            held.0.pop();
        });
        posted_with_no_check(&mut desk, window);
    } else {
        println!("{NOT_RUN}: its window lists no two fields First and Second and no line told:");
    }

    drop(job);
    desk.end();
    let gone = wait_for(|| (!desktops().contains(&desktop)).then_some(()));
    assert!(gone.is_some(), "{desktop} is still in {:?}", desktops());
}
