//! Runs the built binary with `act --mode auto` on a real X server and a
//! real accessibility bus. Ignored by default; run as `linux_act.rs` says,
//! with what it needs: `env XDG_RUNTIME_DIR="$(mktemp -d)"
//! GSETTINGS_BACKEND=memory xvfb-run -a dbus-run-session -- cargo test
//! -p offhand --test linux_auto -- --ignored --nocapture`.
//!
//! The test starts a window manager and two GTK demo windows and stops them
//! by the process ids it started them under. Where the front and the
//! keyboard are is read with `xprop` and `xdpyinfo`, which take no word of
//! offhand's for it.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

mod linux_act_started;

use linux_act_started::start;

const PATIENCE: Duration = Duration::from_secs(20);
const DEMO: &str = "gtk3-demo";
const TITLE: &str = "Entry Buffer";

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

/// What `program` prints when run with `args`.
fn printed(program: &str, args: &[&str]) -> String {
    let output = Command::new(program).args(args).output();
    let output = output.unwrap_or_else(|error| panic!("{program} runs: {error}"));
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// What `offhand <args> --json` prints with the settings of `config`.
fn offhand(config: &str, args: &[&str]) -> Value {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let output = Command::new(env!("CARGO_BIN_EXE_offhand"))
        .args(args)
        .arg("--json")
        .arg("--config")
        .arg(fixtures.join(config))
        // The list of agents is in the home folder: not in the person's.
        .env("HOME", env!("CARGO_TARGET_TMPDIR"))
        .output()
        .expect("the offhand binary runs");
    serde_json::from_slice(&output.stdout).expect("one JSON object")
}

/// A window as `observe` reads it.
struct Read {
    handle: String,
    mark: String,
    /// The number and the value of the field that shows its text, if any.
    field: Option<(u64, String)>,
}

/// The window titled `title`, read. The demo opens it as a dialog of its
/// own window, and a dialog is not listed: what says so is taken off it.
fn observe(title: &str) -> Option<Read> {
    printed("xprop", &["-name", title, "-remove", "WM_TRANSIENT_FOR"]);
    let read = offhand("empty.toml", &["observe", "--title", title]);
    let data = &read["data"];
    let field = data["snapshot"]["elements"].as_array()?.iter().find(|one| {
        let field = one["role"] == "field" && one["capabilities"]["set_value"] == true;
        field && one["state"]["password"] == false
    });
    let field = field.map(|one| {
        let value = one["value"].as_str().unwrap_or_default();
        (one["id"].as_u64().expect("a number"), value.to_owned())
    });
    Some(Read {
        handle: data["window"]["handle"].to_string(),
        mark: data["mark"].as_str()?.to_owned(),
        field,
    })
}

/// The window once two reads in a row have one mark.
fn settled(title: &str) -> Read {
    let read = wait_for(|| {
        let (first, second) = (observe(title)?, observe(title)?);
        (first.mark == second.mark).then_some(second)
    });
    read.unwrap_or_else(|| panic!("offhand reads the window {title:?}"))
}

/// What `lines` came to in auto mode on the window as it is now, `#FIELD`
/// in them being its field.
fn auto(config: &str, lines: &[&str]) -> Value {
    let read = settled(TITLE);
    let (id, _) = read.field.expect("the window has its field");
    let lines: Vec<String> = (lines.iter())
        .map(|line| line.replace("#FIELD", &format!("#{id}")))
        .collect();
    let args = ["act", "--mode", "auto", "--window", &read.handle];
    let args = args.into_iter().chain(["--snapshot", &read.mark]);
    let args: Vec<&str> = args.chain(lines.iter().map(String::as_str)).collect();
    offhand(config, &args)["data"].take()
}

/// Waits until the field reads `text`.
fn reads(text: &str) {
    let field = || observe(TITLE)?.field;
    let read = wait_for(|| field().filter(|(_, value)| value == text));
    assert!(read.is_some(), "the field reads {text:?}: {:?}", field());
}

/// The window in front, as the window manager names it, and the window the
/// server gives the keyboard to.
fn front() -> (String, String) {
    let server = printed("xdpyinfo", &[]);
    let keyboard = server.lines().find(|line| line.starts_with("focus:"));
    let keyboard = keyboard.expect("xdpyinfo says where the keyboard is");
    let front = printed("xprop", &["-root", "_NET_ACTIVE_WINDOW"]);
    (front, keyboard.to_owned())
}

#[test]
#[ignore = "starts a window manager and two GTK demos on the X display and types into a window"]
fn auto_acts_behind_and_types_only_in_front_and_only_when_it_may() {
    let _window_manager = start("openbox", &[]);
    let managed = wait_for(|| (offhand("empty.toml", &["windows"])["ok"] == true).then_some(()));
    managed.expect("offhand lists the windows once a window manager runs");
    let _entries = start(DEMO, &["--run=entry_buffer"]);
    settled(TITLE);
    let _other = start(DEMO, &["--run=spinner"]);
    settled("Spinner");
    let before = front();

    // The field takes its value behind the other window. The keyboard is
    // not in this one, so the text is not typed, and nothing is moved.
    let ran = auto("empty.toml", &["set #FIELD \"apples\"", "type \" and\""]);
    assert_eq!(
        ran["ways"],
        json!([{ "line": 1, "way": "behind" }]),
        "{ran}"
    );
    assert_eq!(ran["stopped"]["code"], "refused", "{ran}");
    reads("apples");
    assert_eq!(front(), before, "the front and the keyboard stay");
    println!(
        "RAN: act --mode auto on a window behind another: `set` ran behind, `type` was refused"
    );

    let ran = auto("empty.toml", &["window front"]);
    assert_eq!(
        ran["ways"],
        json!([{ "line": 1, "way": "screen" }]),
        "{ran}"
    );
    let handle: u64 = (settled(TITLE).handle.parse()).expect("a handle is a number");
    let ours = wait_for(|| {
        front()
            .0
            .trim()
            .ends_with(&format!("# {handle:#x}"))
            .then_some(())
    });
    assert!(ours.is_some(), "the window is in front: {:?}", front());

    // With the window in front the text is typed, where the setting or the
    // person lets it. Nobody answers the question here, which is a no.
    let lines = ["focus #FIELD", "key end", "type \" pears\""];
    for (config, why) in [
        ("auto_never.toml", "drive.allow = \"never\""),
        ("auto_ask.toml", "nobody at the machine answered"),
    ] {
        let ran = auto(config, &lines);
        assert_eq!(
            ran["ways"],
            json!([{ "line": 1, "way": "behind" }]),
            "{ran}"
        );
        assert_eq!(ran["stopped"]["code"], "needs_drive", "{ran}");
        let said = ran["stopped"]["message"].as_str().unwrap_or_default();
        assert!(said.contains(why), "{said}");
        reads("apples");
        println!("RAN: act --mode auto with {config}: `key` was needs_drive: {said}");
    }
    let ran = auto("empty.toml", &lines);
    let ways = json!([
        { "line": 1, "way": "behind" },
        { "line": 2, "way": "real_input" },
        { "line": 3, "way": "real_input" },
    ]);
    assert_eq!(
        (&ran["stopped"], &ran["ways"]),
        (&Value::Null, &ways),
        "{ran}"
    );
    reads("apples pears");
    println!(
        "RAN: act --mode auto on the window in front: `focus` ran behind, `key` and `type` with real input"
    );
}
