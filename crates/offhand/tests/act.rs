//! Runs the built binary with `act` in a real mode. Without `--ignored`
//! these stop before the screen is read; what a batch does and prints is
//! tested against a scripted desktop, beside the source.
//!
//! The ignored test acts on the real desktop; run it by hand with
//! `cargo test -p offhand --test act -- --ignored --nocapture`. It starts
//! its own Character Map, reads and acts on that one window, found by the
//! id of the process it started, and stops that process. It presses the one
//! check box, twice, and never "Copy", which would write the clipboard.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn offhand(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_offhand"))
        .args(args)
        // On Linux offhand has a platform where an X11 display is named,
        // so the test for a computer without one names none.
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        // The list of agents is in the home folder: not in the person's.
        .env("HOME", env!("CARGO_TARGET_TMPDIR"))
        .env("USERPROFILE", env!("CARGO_TARGET_TMPDIR"))
        .output()
        .expect("the offhand binary runs")
}

fn test_file(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(relative)
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n")
}

fn golden(name: &str) -> String {
    fs::read_to_string(test_file("golden").join(name))
        .expect("a readable golden file")
        .replace("\r\n", "\n")
}

/// `act --json` with the test's config, in `mode`, with `options`.
fn act_json(mode: &str, options: &[&str]) -> Output {
    let config = test_file("fixtures/empty.toml").display().to_string();
    let fixed = ["act", "--json", "--config", &config, "--mode", mode];
    offhand(&[&fixed[..], options].concat())
}

#[test]
fn a_real_mode_without_a_window_and_a_mark_is_refused_on_every_os() {
    let output = act_json("drive", &["click #3"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), golden("act_needs_target.json"));

    for options in [
        &["--window", "1", "click #3"][..],
        &["--snapshot", "0", "click #3"][..],
    ] {
        let output = act_json("background", options);
        assert_eq!(output.status.code(), Some(1), "{options:?}");
        let shown = stdout(&output);
        assert!(shown.contains(r#""code": "invalid_args""#), "{shown}");
        assert!(shown.contains("background mode acts on one window"));
    }
}

#[test]
fn a_real_mode_checks_its_lines_before_it_reads_the_screen() {
    let output = act_json(
        "background",
        &["--window", "1", "--snapshot", "0", "fly #3"],
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(stdout(&output).contains(r#""code": "invalid_command""#));
}

/// A dry run reads no screen, so the gate cannot know what is at a point:
/// it says so for a press there, and lets a move through.
#[test]
fn a_dry_run_shows_what_the_gate_says_of_a_point() {
    let config = test_file("fixtures/empty.toml").display().to_string();
    let output = offhand(&["act", "--config", &config, "click 640,400", "move 640,400"]);
    assert_eq!(output.status.code(), Some(0));
    let shown = stdout(&output);
    let asked = "  confirm  click 640,400    (nothing says what is at the point 640,400, so a \
                 press there cannot be judged)\n  allow    move 640,400\n";
    assert!(shown.ends_with(asked), "{shown}");
}

#[test]
fn help_lists_what_a_real_mode_needs() {
    let shown = stdout(&offhand(&["act", "--help"]));
    assert!(shown.contains("--snapshot <mark>"));
    assert!(shown.contains("stale_ref"));
    assert!(shown.contains("background, auto and drive refuse a point here"));
}

/// offhand reads the screen on Windows only, so far. On Linux the reason is
/// that no X11 display is named to it, and on macOS that it has no platform
/// yet, so each has its golden file.
#[cfg(not(windows))]
#[test]
fn a_real_mode_is_refused_where_no_platform_exists() {
    let frozen = if cfg!(target_os = "linux") {
        "act_unsupported_linux.json"
    } else {
        "act_unsupported.json"
    };
    for mode in ["background", "auto", "drive"] {
        let output = act_json(mode, &["--window", "1", "--snapshot", "0", "click #3"]);
        assert_eq!(output.status.code(), Some(1), "{mode}");
        assert_eq!(stdout(&output), golden(frozen), "{mode}");
    }
}

#[cfg(windows)]
mod desktop {
    use std::process::{Child, Command};
    use std::thread::sleep;
    use std::time::{Duration, Instant};

    use super::{offhand, stdout};

    /// Character Map, stopped when the test ends, however it ends.
    struct CharacterMap(Child);

    impl Drop for CharacterMap {
        fn drop(&mut self) {
            _ = self.0.kill();
            _ = self.0.wait();
        }
    }

    /// Asks again until `ask` answers or ten seconds have passed.
    fn wait_for<T>(mut ask: impl FnMut() -> Option<T>) -> Option<T> {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let answer = ask();
            if answer.is_some() || Instant::now() > deadline {
                return answer;
            }
            sleep(Duration::from_millis(200));
        }
    }

    /// The handle of the main window of the process `id`, which Windows
    /// PowerShell knows without listing any other window.
    fn main_window(id: u32) -> Option<String> {
        let ask = format!("(Get-Process -Id {id}).MainWindowHandle");
        let output = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &ask])
            .output()
            .ok()?;
        let handle = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        (handle.parse::<u64>().ok()? != 0).then_some(handle)
    }

    /// The mark of the window, and the line of its first check box.
    fn observe(window: &str) -> Option<(String, String)> {
        let output = offhand(&["observe", "--window", window, "--role", "checkbox"]);
        let shown = stdout(&output);
        let mut lines = shown.lines();
        let mark = lines.next()?.strip_prefix("snapshot ")?.to_owned();
        let check_box = lines.nth(1)?.trim_start().to_owned();
        Some((mark, check_box))
    }

    #[test]
    #[ignore = "starts Character Map on the real desktop"]
    fn background_acts_on_the_window_its_mark_names_and_on_no_other_reading() {
        let character_map = CharacterMap(
            Command::new("charmap.exe")
                .spawn()
                .expect("Windows ships Character Map"),
        );
        let Some(window) = wait_for(|| main_window(character_map.0.id())) else {
            println!("NOT VERIFIED: the Character Map this test started showed no window");
            return;
        };
        let Some((mark, check_box)) = wait_for(|| observe(&window)) else {
            println!("NOT VERIFIED: observe printed no mark and check box for Character Map");
            return;
        };
        assert!(check_box.contains(" unchecked"), "{check_box}");
        let id = check_box.split(' ').next().expect("a line starts with #id");
        let click = format!("click {id}");
        let act = |mark: &str, json: &[&str]| {
            let fixed = ["act", "--mode", "background", "--window", &window];
            offhand(&[&fixed[..], json, &["--snapshot", mark, &click]].concat())
        };

        let ran = act(&mark, &[]);
        // The check box opens more of the window, and a look sees it.
        let said = stdout(&ran);
        let ran_one = "background on the person's desktop: ran 1 line\n";
        let seen = said.strip_prefix(&format!("{ran_one}screen changed, seen at look "));
        assert!(seen.is_some_and(|look| look.ends_with('\n')), "{said}");
        assert_eq!(ran.status.code(), Some(0));
        let checked = |seen: &(String, String)| seen.1.contains(" checked");
        let after = wait_for(|| observe(&window).filter(checked));
        let (changed, _) = after.expect("the press checked the box");
        // The checked box opens more of the window, so every ref is new.
        assert_ne!(changed, mark);

        for stale in [mark.as_str(), "0000000000000000"] {
            let refused = act(stale, &["--json"]);
            assert_eq!(refused.status.code(), Some(1), "{stale}");
            let said = stdout(&refused);
            assert!(said.contains(r#""code": "stale_ref""#), "{stale}: {said}");
            assert!(said.contains("`offhand observe` again"), "{stale}: {said}");
        }
        let still = observe(&window).expect("the window can be read again");
        assert!(checked(&still), "a refused batch pressed nothing");

        // Back as it was, with the mark of what is there now.
        assert_eq!(act(&changed, &[]).status.code(), Some(0));
        let back = wait_for(|| observe(&window).filter(|seen| !checked(seen)));
        assert_eq!(back.map(|seen| seen.0), Some(mark));
        println!(
            "RAN: observe, act --mode background --snapshot <mark>, the effect read back, \
             and stale_ref for the old mark and a wrong one, on a Character Map of the test's own"
        );
    }
}
