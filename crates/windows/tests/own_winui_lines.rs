//! `set`, `type` and `key` lines of a session for the controls of a WinUI 3
//! window, on a desktop of offhand's own: which of them the controls take,
//! and what the others are stopped with. Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_winui_lines -- --ignored --nocapture`.
//!
//! Each line that starts `MEASURED:` says what a line was answered with,
//! then what the controls hold, what the window itself tells (which control
//! has its keyboard, whether it is the active window, how often its button
//! was pressed, the last key that came down in it and how its dialog ended),
//! and which control UI Automation says has the keyboard. The outcomes are
//! those of `Stand::measured`. `NOT VERIFIED` stands where no stand-in was
//! built or shown, with what the build or Windows said of it.
//!
//! What it holds offhand to:
//!
//! - Whatever a line is answered with, the controls it does not name hold at
//!   most one character more than before (`Stand::ran`).
//! - The ten lines that worked in a run (`lines`) are not answered with a
//!   window that is as it was, or that is otherwise than they say.
//! - A combo box gets no text and no key, and a field no Enter and no
//!   Escape while a dialog is open, whose button Yes no key presses.
//!
//! The rest it prints: a field that gives the keyboard to another, a dialog
//! in the window, a flyout in the window and one that may leave it, the
//! window minimized, and a key line for what the stand-in did not put in its
//! window. The last lines but those of the minimized window are no
//! measurement of offhand: each asks a control to take the keyboard in a way
//! that posts nothing to another app, with none of offhand's checks, and says
//! what the window told after it.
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
#[allow(dead_code)]
#[path = "foreground/uia.rs"]
mod uia;

use std::time::Instant;

use own_browser_edge::{Job, start};
use own_desk::{desktops, wait_for};
use own_mouse_desk::{Desk, own_platform};
use own_winui::stand::{Held, Ran, Stand, listed};
use uia::Uia;

const NOT_RUN: &str = "NOT VERIFIED: set, type and key on a control of a WinUI window";

/// The controls the stand-in put in its window, by their names.
const OWN: [&str; 12] = [
    "First",
    "Second",
    "Go",
    "Hands on",
    "Hands on later",
    "Pick",
    "Pick or write",
    "Ask",
    "More",
    "Further",
    "Inside",
    "Outside",
];

/// That the control called `name` holds `text` more than before, and each
/// of `others` what it held.
fn typed(
    name: &'static str,
    text: &'static str,
    others: &'static [&'static str],
) -> impl Fn(&Held, &Held) -> bool {
    move |before, now| {
        let kept = |other: &&str| now.of(other) == before.of(other);
        now.of(name) == format!("{}{text}", before.of(name)) && others.iter().all(kept)
    }
}

/// `Stand::measured` for lines that worked in a run: a window that is as it
/// was after them, or otherwise than they say, fails.
fn works(
    stand: &mut Stand,
    what: &str,
    lines: &str,
    arrived: impl Fn(&Held, &Held) -> bool,
) -> Ran {
    let measured = stand.measured(what, lines, arrived);
    let (outcome, ran) = measured.expect("the window lists its controls");
    let wrong = matches!(outcome, "DID SOMETHING ELSE" | "DID NOT ARRIVE");
    assert!(!wrong, "{what}: {outcome}");
    ran
}

fn lines(stand: &mut Stand) {
    works(stand, "set", "set {First} \"one\"", |_, now| {
        now.of("First") == "one"
    });
    let lines = "focus {Second}\ntype \"two\"";
    let what = "type, for the field that has not the keyboard";
    let ran = works(stand, what, lines, typed("Second", "two", &["First"]));
    assert_eq!(ran.now.of("First"), "one", "{what}: {:?}", ran.stopped);
    let lines = "focus {Second}\nkey x";
    let arrived = typed("Second", "x", &["First"]);
    works(stand, "key, a character", lines, arrived);
    let lines = "focus {First}\nkey end\nkey backspace";
    works(stand, "key, by its name", lines, |before, now| {
        let mut less = before.of("First").to_owned();
        less.pop().is_some() && now.of("First") == less && now.of("Second") == before.of("Second")
    });
    let lines = "focus {First}\ntype \"é😀\"";
    let arrived = typed("First", "é😀", &["Second"]);
    works(stand, "type, outside ASCII", lines, arrived);
    let moved = |to: &'static str| move |_: &Held, now: &Held| now.told.contains(to);
    let lines = "focus {First}\nkey tab";
    works(stand, "key tab", lines, moved("keyboard in Second"));
    let lines = "focus {Second}\nkey shift+tab";
    works(stand, "key, with shift", lines, moved("keyboard in First"));
    let pressed = |times: &'static str| {
        move |before: &Held, now: &Held| !before.told.contains(times) && now.told.contains(times)
    };
    let lines = "focus {Go}\nkey enter";
    works(
        stand,
        "key enter, on the button",
        lines,
        pressed("pressed 1"),
    );
    let lines = "focus {Go}\nkey space";
    works(
        stand,
        "key space, on the button",
        lines,
        pressed("pressed 2"),
    );
    let lines = "focus {Second}\nkey ctrl+a\ntype \"z\"";
    works(stand, "key, with ctrl", lines, |before, now| {
        now.of("Second") == "z" && now.of("First") == before.of("First")
    });
}

/// What a character of a text takes, from a line with one and a line with 21.
fn cost(stand: &mut Stand) {
    let lines = "focus {Second}\ntype \"a\"";
    let one = works(
        stand,
        "type, one character",
        lines,
        typed("Second", "a", &[]),
    );
    let lines = "focus {Second}\ntype \"bcdefghijklmnopqrstuv\"";
    let arrived = typed("Second", "bcdefghijklmnopqrstuv", &["First"]);
    let more = works(stand, "type, 21 characters", lines, arrived);
    let each = more.took.saturating_sub(one.took) / 20;
    let (one, more) = (one.took, more.took);
    println!(
        "MEASURED: a character of a text took {each:.1?}: the lines with one took {one:.1?} and \
         those with 21 {more:.1?}, each with the look at the window after them"
    );
}

/// What a key line is answered with that names what the stand-in did not put
/// in its window: the window, what holds its controls, and its title bar.
/// The key is End and Home in turn, so that the window tells of each one that
/// came down in it.
fn others(stand: &mut Stand) {
    stand.desk.observe();
    let listing = listed(&stand.desk.text);
    let others = listing
        .iter()
        .filter(|one| !OWN.contains(&one.name.as_str()) && !one.name.starts_with("told:"));
    for (at, one) in others.enumerate() {
        let (key, line) = (["end", "home"][at % 2], &one.line);
        if !line.split(' ').any(|word| word == "focus") {
            println!("MEASURED: no key line names the listed `{line}`: it lists no `focus`");
            continue;
        }
        let lines = format!("focus {}\nkey {key}", one.id);
        let Some(ran) = stand.ran(&lines, |before, now| now.told != before.told) else {
            continue;
        };
        let answer = ran.stopped.unwrap_or_else(|| {
            let (before, now) = (ran.before.told, ran.now.told);
            format!("it ran whole; the window told{before:?} and now tells{now:?}")
        });
        println!("MEASURED: `key {key}` for the listed `{line}`: {answer}");
    }
}

/// Text for a field that gives the keyboard to Second as it gets it, and for
/// one that does so as the next thing its app does.
fn hands_on(stand: &mut Stand) {
    for name in ["Hands on", "Hands on later"] {
        let what = format!("type, for the field {name:?}, which gives the keyboard to Second");
        let lines = format!("focus {{{name}}}\ntype \"abcd\"");
        stand.measured(&what, &lines, typed(name, "abcd", &["Second"]));
    }
}

/// `lines`, which must be stopped with the controls as they were.
fn refused(stand: &mut Stand, what: &str, lines: &str) {
    if let Some((outcome, _)) = stand.measured(what, lines, |_, _| false) {
        assert_eq!(outcome, "REFUSED", "{what}");
    }
}

/// Text and a key for a combo box, for one that can be written in, and for
/// a field that is listed inside one.
fn combo_boxes(stand: &mut Stand) {
    for name in ["Pick", "Pick or write"] {
        for line in ["type \"p\"", "key down"] {
            let what = format!("{line}, for the combo box {name:?}");
            refused(stand, &what, &format!("focus {{{name}}}\n{line}"));
        }
    }
    stand.desk.observe();
    let listing = listed(&stand.desk.text);
    let fields = listing.iter().filter(|one| one.role == "field");
    for one in fields.filter(|one| !OWN.contains(&one.name.as_str())) {
        let what = format!("type, for the listed `{}`", one.line);
        refused(stand, &what, &format!("focus {}\ntype \"p\"", one.id));
    }
}

fn thread(stand: &Stand, when: &str) {
    let windows = own_winui::of_thread(stand.window);
    println!("RAN: {when} the windows of the stand-in's thread are {windows:#?}");
}

/// A dialog that the app draws in its window, with the field Answer and the
/// buttons Yes, which Enter presses, and No: text for a field behind it and
/// for the one in it, and Enter and Escape for both.
fn dialog(stand: &mut Stand) {
    let what = "click, on the button that opens a dialog in the window";
    stand.measured(what, "click {Ask}", |_, now| now.lists("Answer"));
    println!(
        "RAN: with its dialog open the window lists:\n{}",
        stand.desk.text
    );
    thread(stand, "with its dialog open");
    let (what, lines) = (
        "type, for a field behind a dialog",
        "focus {First}\ntype \"b\"",
    );
    stand.measured(what, lines, typed("First", "b", &["Answer"]));
    let (what, lines) = (
        "type, for a field in a dialog",
        "focus {Answer}\ntype \"in\"",
    );
    stand.measured(what, lines, typed("Answer", "in", &["First"]));
    for key in ["enter", "escape"] {
        for name in ["Answer", "First"] {
            let what = format!("key {key}, for the field {name} while a dialog is open");
            refused(stand, &what, &format!("focus {{{name}}}\nkey {key}"));
        }
    }
    let what = "click, on the button No of the dialog";
    stand.measured(what, "click {No}", |_, now| {
        now.told.contains("dialog ended")
    });
    let told = stand.held().told;
    let yes = told.contains("ended Primary");
    assert!(
        !yes,
        "a key for a field pressed the dialog's button Yes:{told}"
    );
}

/// The flyout of `button`, which holds `field`: where the app draws it, and
/// text and a key for the field.
fn flyout(stand: &mut Stand, button: &'static str, field: &'static str) {
    let what = format!("click, on the button {button}, which opens a flyout");
    stand.measured(&what, &format!("click {{{button}}}"), |_, now| {
        now.lists(field)
    });
    println!(
        "RAN: with the flyout of {button} open the window lists:\n{}",
        stand.desk.text
    );
    thread(stand, &format!("with the flyout of {button} open"));
    let what = format!("type, for the field {field} of a flyout");
    let lines = format!("focus {{{field}}}\ntype \"f\"");
    stand.measured(&what, &lines, typed(field, "f", &["First", "Second"]));
    let what = format!("key end, for the field {field} of a flyout");
    let lines = format!("focus {{{field}}}\nkey end");
    stand.measured(&what, &lines, |before, now| now.told != before.told);
    // Escape, with its scan code, closes a flyout that has the keyboard.
    let what = format!("Escape posted to InputSiteWindowClass with the flyout of {button} open");
    stand.asked(&what, |stand| stand.keyed(0x1B, 0x01));
}

fn minimized(stand: &mut Stand) {
    let stopped = stand.desk.run("window minimize").stopped;
    let stopped = stopped.map(|stop| stop.error.to_string());
    let is = own_winui::minimized(stand.window);
    println!(
        "RAN: `window minimize` was stopped with {stopped:?}, and Windows says that the window \
         is minimized: {is}"
    );
    let (what, lines) = (
        "type, for a field of a minimized window",
        "focus {First}\ntype \"m\"",
    );
    stand.measured(what, lines, typed("First", "m", &["Second"]));
}

#[test]
#[ignore = "makes a desktop of its own, builds a WinUI 3 app with the .NET SDK and starts it there"]
fn set_type_and_key_on_the_controls_of_a_winui_window_work_or_say_why_not() {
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

    let (desk, uia) = (Desk::new(platform, window), Uia::new(false));
    let mut stand = Stand { desk, uia, window };
    // A window is listed before it has drawn what is in it.
    let parts = [
        "\"First\"",
        "\"Second\"",
        "\"Go\"",
        "\"Further\"",
        "\"told:",
    ];
    let whole = wait_for(|| {
        stand.desk.observe();
        let whole = parts.iter().all(|part| stand.desk.text.contains(part));
        whole.then_some(())
    });
    println!("RAN: the window lists:\n{}", stand.desk.text);
    for (inside, class) in own_winui::inside(window) {
        let element = stand.uia.root(inside);
        let element = element.map(|it| (uia::pair(&it), uia::name(&it)));
        println!("RAN: the window of class {class:?} inside it is to UI Automation {element:?}");
    }
    if whole.is_some() {
        let above = stand
            .control("First")
            .map(|it| stand.uia.above(&it, stand.hwnd()));
        println!("RAN: of the field First, {above:?}");
        let has = own_winui::thread_has(window);
        println!("RAN: the window's thread has, {has}");
        lines(&mut stand);
        cost(&mut stand);
        others(&mut stand);
        hands_on(&mut stand);
        combo_boxes(&mut stand);
        dialog(&mut stand);
        flyout(&mut stand, "More", "Inside");
        flyout(&mut stand, "Further", "Outside");
        stand.asks();
        let has = own_winui::thread_has(window);
        println!("RAN: the window's thread has, {has}");
        minimized(&mut stand);
    } else {
        println!("{NOT_RUN}: its window lists no First, Second, Go, Further and line told:");
    }

    let Stand { desk, uia, .. } = stand;
    drop((uia, job));
    desk.end();
    let gone = wait_for(|| (!desktops().contains(&desktop)).then_some(()));
    assert!(gone.is_some(), "{desktop} is still in {:?}", desktops());
}
