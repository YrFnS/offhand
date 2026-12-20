//! Runs the built binary with `act` in drive and in background mode on a
//! real X server and a real accessibility bus. Ignored by default; run under a private virtual
//! server with a session bus and a runtime directory of their own (why: `crates/linux/src/platform_tests.rs`),
//! so that nothing shows on a desktop and no bus of a desktop is asked:
//! `env XDG_RUNTIME_DIR="$(mktemp -d)" GSETTINGS_BACKEND=memory xvfb-run -a
//! dbus-run-session -- cargo test -p offhand --test linux_act -- --ignored --nocapture`.
//! It needs `openbox`, `gtk3-demo`, the accessibility bus, `xprop` and
//! `xdpyinfo` (Debian: `openbox`, `gtk-3-examples`, `at-spi2-core`, `dbus`,
//! `x11-utils`).
//!
//! Each test starts a window manager and one GTK demo window, the last a
//! second one, and stops them by the process ids it started them under. The demo is told to use
//! X11 only, so it opens on the display `DISPLAY` names and never on a
//! Wayland desktop. What the test holds of the demo is only this: the Entry
//! Buffer window has a field that shows its text and a password field that
//! hides the same text.
//!
//! Each line goes through the binary as a person's harness would send it:
//! `observe`, then `act --mode drive` with the mark `observe` printed, and
//! `observe` again to read what the line did. A click on an element goes
//! through the element's fresh read (`Platform::element`), and a key goes
//! to the element the keyboard is on (`Platform::focused`), and so does
//! typed text. In background
//! mode a `set` and a `focus` go through accessibility calls of the app,
//! and a `check` on a field, which has no box to check, is `unsupported`.
//! A `window` line asks the window manager, and what it then keeps is read
//! with `xprop` and `xdpyinfo`, which take no word of offhand's for it.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::Value;
mod linux_act_settle;

const PATIENCE: Duration = Duration::from_secs(20);
const DEMO: &str = "gtk3-demo";

/// The tests take turns: each starts a window manager and a demo window of
/// the same title on the one display.
static TURN: Mutex<()> = Mutex::new(());

fn turn() -> MutexGuard<'static, ()> {
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A program this test started, stopped when the test ends, however it
/// ends.
struct Started(Child);

impl Drop for Started {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

fn start(program: &str, arguments: &[&str]) -> Started {
    let started = Command::new(program)
        .args(arguments)
        .env("GDK_BACKEND", "x11")
        .env_remove("WAYLAND_DISPLAY")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    Started(started.unwrap_or_else(|error| panic!("{program} starts: {error}")))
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

/// What `offhand <args>` prints with the defaults for settings, when it
/// ends with 0.
fn offhand(args: &[&str]) -> Result<String, String> {
    let config = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/empty.toml");
    let output = Command::new(env!("CARGO_BIN_EXE_offhand"))
        .args(args)
        .arg("--config")
        .arg(config)
        .output()
        .expect("the offhand binary runs");
    let printed = String::from_utf8_lossy(&output.stdout).into_owned();
    if output.status.success() {
        Ok(printed)
    } else {
        Err(printed)
    }
}

fn json(printed: &str) -> Value {
    serde_json::from_str(printed).expect("one JSON object")
}

/// The window titled `title` as `observe --json` reads it: its handle, its
/// mark and its elements.
struct Read {
    handle: String,
    mark: String,
    elements: Vec<Value>,
}

fn observe(title: &str) -> Option<Read> {
    let printed = offhand(&["observe", "--title", title, "--json"]).ok()?;
    let printed = json(&printed);
    let data = &printed["data"];
    Some(Read {
        handle: data["window"]["handle"].to_string(),
        mark: data["mark"].as_str()?.to_owned(),
        elements: data["snapshot"]["elements"].as_array()?.clone(),
    })
}

/// The window once two reads in a row have one mark: it is listed a moment
/// before its app says what is in it, and may go on filling it.
fn settled(title: &str) -> Read {
    let read = wait_for(|| {
        let (first, second) = (observe(title)?, observe(title)?);
        (first.mark == second.mark).then_some(second)
    });
    read.unwrap_or_else(|| panic!("offhand reads the window {title:?}"))
}

/// What `act --mode drive` did with `line`, on the window `read` was taken
/// from: the number of lines it ran, or what stopped the batch.
fn drive(read: &Read, line: &str) -> Result<u64, String> {
    act_in("drive", read, line)
}

fn act_in(mode: &str, read: &Read, line: &str) -> Result<u64, String> {
    let args = ["act", "--mode", mode, "--window", &read.handle];
    let args = [&args[..], &["--snapshot", &read.mark, "--json", line]].concat();
    let printed = json(&offhand(&args).unwrap_or_else(|printed| printed));
    let done = printed["data"]["done"].as_u64();
    match (&printed["data"]["stopped"], done) {
        (Value::Null, Some(done)) if printed["ok"] == true => Ok(done),
        _ => Err(printed.to_string()),
    }
}

/// The line of `act` that does what a harness would: it is tried until the
/// window manager has put the window in front, which drive mode asks of the
/// window, and each try reads the window again.
fn drive_when_in_front(title: &str, line: impl Fn(&Read) -> String) {
    let ran = wait_for(|| {
        let read = observe(title)?;
        drive(&read, &line(&read)).ok()
    });
    assert_eq!(ran, Some(1), "{title:?}: the line ran");
}

fn element(read: &Read, id: u64) -> &Value {
    let found = read.elements.iter().find(|one| one["id"] == id);
    found.unwrap_or_else(|| panic!("the element #{id} is in the read"))
}

/// The id of the first element that `is` holds for.
fn first(read: &Read, is: impl Fn(&Value) -> bool) -> u64 {
    let found = read.elements.iter().find(|one| is(one));
    found
        .and_then(|one| one["id"].as_u64())
        .expect("an element of the kind")
}

#[test]
#[ignore = "starts a window manager and a GTK demo on the X display and drives its window"]
fn a_click_on_an_element_a_key_and_typed_text_change_what_the_next_observe_reads() {
    let _turn = turn();
    // On a display that has a window manager already, this one ends itself.
    let _window_manager = start("openbox", &[]);
    let managed = wait_for(|| offhand(&["windows"]).ok());
    managed.expect("offhand lists the windows once a window manager runs");
    let _entries = start(DEMO, &["--run=entry_buffer"]);
    let title = "Entry Buffer";
    let read = settled(title);
    let shows = |one: &Value| {
        let field = one["role"] == "field" && one["capabilities"]["set_value"] == true;
        field && one["state"]["password"] == false
    };
    let hides = |one: &Value| one["role"] == "field" && one["state"]["password"] == true;
    let (plain, hidden) = (first(&read, shows), first(&read, hides));
    let focused = |read: &Read, id: u64| element(read, id)["state"]["focused"] == true;

    // A click on the password field takes the keyboard to it. It is judged
    // by the element's fresh read, which gives no value for it.
    drive_when_in_front(title, |read| format!("click #{}", first(read, hides)));
    let moved = wait_for(|| {
        let after = observe(title)?;
        let (plain, hidden) = (first(&after, shows), first(&after, hides));
        (focused(&after, hidden) && !focused(&after, plain)).then_some(())
    });
    assert!(
        moved.is_some(),
        "the next observe reads the keyboard on the password field"
    );
    println!(
        "RAN: offhand act --mode drive \"click #{hidden}\" on {DEMO} entry_buffer: the next observe reads the password field focused"
    );

    // A key goes to the field that has the keyboard, which a click gave it.
    drive_when_in_front(title, |read| format!("click #{}", first(read, shows)));
    let before = element(&settled(title), plain)["value"]
        .as_str()
        .unwrap_or_default()
        .len();
    drive_when_in_front(title, |_| "key x".to_owned());
    let typed = wait_for(|| {
        let after = observe(title)?;
        let field = element(&after, first(&after, shows));
        let value = field["value"].as_str()?.to_owned();
        (value.len() == before + 1 && value.contains('x')).then_some(value)
    });
    let typed = typed.expect("the field shows the key that was sent");
    println!(
        "RAN: offhand act --mode drive \"click #{plain}\" and \"key x\" on {DEMO} entry_buffer: the field reads {typed:?}"
    );

    // Text goes to the same field whatever the layout: an accented Latin
    // letter, a Greek one, an Arabic one and one outside the Basic
    // Multilingual Plane, which no key of the server's US layout gives.
    let text = "é λ ع 😀";
    drive_when_in_front(title, |_| format!("type \"{text}\""));
    let typed = wait_for(|| {
        let after = observe(title)?;
        let field = element(&after, first(&after, shows));
        let value = field["value"].as_str()?.to_owned();
        value.ends_with(text).then_some(value)
    });
    let typed = typed.expect("the field shows the text that was typed");
    println!(
        "RAN: offhand act --mode drive \"type {text:?}\" on {DEMO} entry_buffer: the field reads {typed:?}"
    );
}

/// The line of `act --mode background` that `line` gives, tried until its
/// window is the active one, which `focus` asks of it, and each try reads
/// the window again.
fn background_when_active(title: &str, line: impl Fn(&Read) -> String) {
    let ran = wait_for(|| {
        let read = observe(title)?;
        act_in("background", &read, &line(&read)).ok()
    });
    assert_eq!(ran, Some(1), "{title:?}: the line ran");
}

#[test]
#[ignore = "starts a window manager and a GTK demo on the X display and acts on its window"]
fn a_set_and_a_focus_in_background_mode_change_what_the_next_observe_reads() {
    let _turn = turn();
    let _window_manager = start("openbox", &[]);
    let managed = wait_for(|| offhand(&["windows"]).ok());
    managed.expect("offhand lists the windows once a window manager runs");
    let _entries = start(DEMO, &["--run=entry_buffer"]);
    let title = "Entry Buffer";
    let read = settled(title);
    let shows = |one: &Value| {
        let field = one["role"] == "field" && one["capabilities"]["set_value"] == true;
        field && one["state"]["password"] == false
    };
    let hides = |one: &Value| one["role"] == "field" && one["state"]["password"] == true;
    let (plain, hidden) = (first(&read, shows), first(&read, hides));

    // The text shows in the field that shows its buffer.
    let text = "written by act";
    background_when_active(title, |read| {
        format!("set #{} \"{text}\"", first(read, shows))
    });
    let written = wait_for(|| {
        let after = observe(title)?;
        let value = element(&after, first(&after, shows))["value"]
            .as_str()?
            .to_owned();
        (value == text).then_some(value)
    });
    assert!(
        written.is_some(),
        "the next observe reads the text that was set"
    );
    println!(
        "RAN: offhand act --mode background \"set #{plain} ...\" on {DEMO} entry_buffer: the field reads {text:?}"
    );

    // The keyboard goes to the password field, whose value stays unread.
    background_when_active(title, |read| format!("focus #{}", first(read, hides)));
    let moved = wait_for(|| {
        let after = observe(title)?;
        let hidden = element(&after, first(&after, hides));
        (hidden["state"]["focused"] == true).then(|| hidden["value"].is_null())
    });
    assert_eq!(
        moved,
        Some(true),
        "the next observe reads the keyboard on the password field"
    );
    println!(
        "RAN: offhand act --mode background \"focus #{hidden}\" on {DEMO} entry_buffer: the next observe reads the password field focused, with no value"
    );

    // A field has no box to check: the line is refused and nothing moves.
    let read = settled(title);
    let refused = act_in("background", &read, &format!("check #{plain}"));
    let refused = refused.expect_err("a field cannot be checked");
    assert!(refused.contains("unsupported"), "{refused}");
    println!("RAN: offhand act --mode background \"check #{plain}\" on a field: unsupported");
}

/// What `program` prints when run with `args`.
fn printed(program: &str, args: &[&str]) -> String {
    let output = Command::new(program).args(args).output();
    let output = output.unwrap_or_else(|error| panic!("{program} runs: {error}"));
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// What the display holds, by its own tools: the window the window manager
/// names as in front, the window the server gives the keyboard to, and the
/// state the window manager keeps for the window `handle` names.
fn held(handle: &str) -> (String, String, String) {
    let front = printed("xprop", &["-root", "_NET_ACTIVE_WINDOW"]);
    let server = printed("xdpyinfo", &[]);
    let keyboard = server.lines().find(|line| line.starts_with("focus:"));
    let state = printed("xprop", &["-id", handle, "WM_STATE"]);
    let keyboard = keyboard.expect("xdpyinfo says where the keyboard is");
    (front.trim().to_owned(), keyboard.to_owned(), state)
}

/// Whether `front`, as `xprop` prints it, names the window `handle`.
fn names(front: &str, handle: &str) -> bool {
    let handle: u64 = handle.parse().expect("a handle is a number");
    front.ends_with(&format!("# {handle:#x}"))
}

#[test]
#[ignore = "starts a window manager and two GTK demos on the X display and drives a window"]
fn a_minimized_window_comes_back_with_window_front_and_not_with_window_restore() {
    let _turn = turn();
    let _window_manager = start("openbox", &[]);
    let managed = wait_for(|| offhand(&["windows"]).ok());
    managed.expect("offhand lists the windows once a window manager runs");
    let _entries = start(DEMO, &["--run=entry_buffer"]);
    let title = "Entry Buffer";
    let ours = settled(title).handle;
    // The window of another app, for the front and the keyboard to be on.
    let _other = start(DEMO, &["--run=spinner"]);
    settled("Spinner");

    assert_eq!(drive(&settled(title), "window minimize"), Ok(1));
    let elsewhere = |held: &(String, String, String)| {
        held.2.contains("Iconic") && held.0.contains("# 0x") && !names(&held.0, &ours)
    };
    let folded = wait_for(|| Some(held(&ours)).filter(elsewhere));
    folded.expect("the window is minimized and another one is in front");
    let pause = Duration::from_millis(300);
    sleep(pause);
    let folded = held(&ours);
    assert!(elsewhere(&folded), "{folded:?}");

    // Bringing it back would give it the front, so `window restore` is
    // refused before anything is asked, and the display stays as it is.
    let read = observe(title).expect("a minimized window is read");
    let refused = drive(&read, "window restore").expect_err("the line is refused");
    assert!(refused.contains(r#""code":"refused""#), "{refused}");
    assert!(refused.contains("run `window front`"), "{refused}");
    sleep(pause);
    assert_eq!(held(&ours), folded, "the front, the keyboard or the window");
    println!(
        "RAN: offhand act --mode drive \"window restore\" on a minimized {DEMO} window with \
         another window in front: refused, naming `window front`; the front stayed {:?}, the \
         keyboard {:?}, and the window minimized",
        folded.0, folded.1
    );

    // `window front` is the line that takes the front, and it brings the
    // window back.
    let read = observe(title).expect("a minimized window is read");
    assert_eq!(drive(&read, "window front"), Ok(1));
    sleep(pause);
    let back = held(&ours);
    assert!(
        names(&back.0, &ours) && back.2.contains("Normal"),
        "{back:?}"
    );
    assert_ne!(back.1, folded.1, "the keyboard came with the front");
    println!(
        "RAN: offhand act --mode drive \"window front\" on that window: it is back, in front \
         ({:?}) and with the keyboard ({:?})",
        back.0, back.1
    );
}
