//! A measurement, not a check: is a drive session paused by a line of its
//! own that acts through accessibility (issue 214)? The watch on the person's
//! mouse and keyboard counts input that does not carry offhand's mark, and an
//! accessibility action may make such input. Ignored by default. One line
//! clicks with the real mouse, so run it by hand and leave the mouse and the
//! keyboard alone meanwhile:
//! `cargo test -p offhand-windows --test drive_pause -- --ignored --nocapture`.
//!
//! It acts on a window of its own, which Windows PowerShell makes: a button
//! that does nothing, a field and a check box. Each line has a drive session
//! of its own and runs as that session's second batch, because input does not
//! count for a moment after the first begins, with a short wait behind it for
//! input that comes after the action. For each line it prints whether it ran
//! and whether the session was paused afterwards, and holds neither to
//! anything. With nobody at the computer, as on GitHub's runner
//! (`scripts/windows-desktop-tests.sh`), a pause is offhand's own doing. The
//! pointer is put back where the person had it.

#![cfg(windows)]

use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::parse_batch;
use offhand_core::config::{Actions, Drive, Limits};
use offhand_core::modes::Mode;
use offhand_core::platform::Platform;
use offhand_core::safety::RiskRules;
use offhand_core::session::{BatchResult, Session};
use offhand_windows::WindowsPlatform;
use windows::Win32::Foundation::POINT;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};

/// A window with a button, which has the keyboard when it opens, a field and
/// a check box.
const WINDOW: &str = "Add-Type -AssemblyName System.Windows.Forms; \
    $form = New-Object Windows.Forms.Form -Property @{ \
        Text='offhand drive pause'; Width=320; Height=200; StartPosition='Manual'; \
        Left=20; Top=20 }; \
    $button = New-Object Windows.Forms.Button -Property @{ \
        Text='Press me'; Left=10; Top=10; Width=120 }; \
    $field = New-Object Windows.Forms.TextBox -Property @{ \
        AccessibleName='Field'; Left=10; Top=50; Width=200 }; \
    $check = New-Object Windows.Forms.CheckBox -Property @{ \
        Text='Check me'; Left=10; Top=90; Width=120 }; \
    $form.Controls.Add($button); $form.Controls.Add($field); $form.Controls.Add($check); \
    $form.Add_Shown({ $form.Activate() }); \
    [Windows.Forms.Application]::Run($form)";

/// The lines, in an order that leaves each something to do: `focus` comes
/// while the button has the keyboard. `click` is the press of drive mode, with
/// the real mouse, and `toggle` is one through accessibility.
const LINES: [&str; 4] = [
    "focus \"Field\"",
    "set \"Field\" \"offhand\"",
    "click \"Press me\"",
    "toggle \"Check me\"",
];

/// The process that shows the window, stopped when the test ends, and where
/// the person had the pointer, which is put back then.
struct Shown(Child, Option<POINT>);

impl Drop for Shown {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
        if let Some(home) = self.1 {
            // SAFETY: the call takes two numbers and no pointer.
            _ = unsafe { SetCursorPos(home.x, home.y) };
        }
    }
}

/// Observes and runs `lines` against that snapshot.
fn run(session: &mut Session, platform: &mut WindowsPlatform, lines: &str) -> BatchResult {
    let number = session.observe(platform).expect("the window is read").0;
    let batch = parse_batch(lines, 10).expect("the lines parse");
    session
        .run(platform, number, &batch)
        .expect("the batch runs")
}

#[test]
#[ignore = "clicks with the real mouse in a window of its own on the real desktop"]
fn whether_a_line_through_accessibility_pauses_its_own_drive_session() {
    let platform = WindowsPlatform::new(Duration::from_secs(5));
    let mut platform = platform.expect("UI Automation starts on a desktop");
    let mut home = POINT::default();
    // SAFETY: `home` is a live `POINT`, which the call fills in.
    let had = unsafe { GetCursorPos(&raw mut home) }.is_ok();
    let shown = Command::new("powershell.exe")
        .args(["-NoProfile", "-Sta", "-Command", WINDOW])
        .creation_flags(CREATE_NO_WINDOW.0)
        .stdin(Stdio::null())
        .spawn();
    let _shown = Shown(
        shown.expect("Windows ships PowerShell"),
        had.then_some(home),
    );
    let deadline = Instant::now() + Duration::from_secs(30);
    let window = loop {
        let listed = platform.windows().expect("the windows are listed");
        let mut listed = listed.iter();
        if let Some(window) = listed.find(|window| window.title == "offhand drive pause") {
            break window.handle;
        }
        assert!(Instant::now() < deadline, "the window is shown");
        sleep(Duration::from_millis(100));
    };

    // Windows does not give the front to a program in the background, as
    // this is after other tests, without a key.
    let drive = Drive {
        front_tap: true,
        ..Drive::default()
    };
    for line in LINES {
        let rules = RiskRules::new(&[], &[], &[]).expect("no rules are valid rules");
        let session = Session::unbound(Mode::Drive, rules, Limits::default(), Actions::default());
        let mut session = session.with_person(&drive);
        session.bind(window).expect("the session had none");
        let came = run(&mut session, &mut platform, "window front");
        if came.stopped.is_some() || session.paused() {
            let (stopped, paused) = (came.stopped.map(|stop| stop.error), session.paused());
            println!(
                "NOT VERIFIED: `{line}`: `window front` before it stopped with {stopped:?} and \
                 left the session paused: {paused}"
            );
            continue;
        }
        let ran = run(&mut session, &mut platform, &format!("{line}\nwait 300"));
        let went = ran.stopped.map_or_else(
            || "ran".to_owned(),
            |stop| format!("stopped at line {}: {}", stop.line, stop.error),
        );
        println!(
            "RAN: `{line}` and a wait of 300 ms in drive mode {went}; the session was paused \
             afterwards: {}",
            session.paused()
        );
    }
}
