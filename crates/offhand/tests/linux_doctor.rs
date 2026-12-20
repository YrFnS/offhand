//! Runs the built binary with `doctor` on a real X server. Ignored by
//! default; run under a private virtual server and session bus, so that
//! nothing shows on a desktop. A desktop's accessibility bus lives at a fixed
//! path in `XDG_RUNTIME_DIR`, and its switch for accessibility is kept
//! through GSettings (at-spi2-core's bus launcher names the key
//! `toolkit-accessibility`), which writes the person's own dconf file unless
//! the backend is memory. So the run gets a private runtime folder and the
//! memory backend; the whole command, from this repository:
//!
//! ```text
//! R=$(mktemp -d /tmp/xdg-XXXXXX); chmod 700 "$R"
//! env -u WAYLAND_DISPLAY GDK_BACKEND=x11 OFFHAND_REQUIRE_DISPLAY=1 \
//!     XDG_RUNTIME_DIR="$R" GSETTINGS_BACKEND=memory \
//!     xvfb-run -a dbus-run-session -- \
//!     cargo test --locked -p offhand --test linux_doctor -- --ignored --nocapture
//! ```
//!
//! It needs `openbox` and `xprop`, and stops openbox by the process id it
//! started it under. `doctor` posts no input and reads no window; the test
//! writes one property on the root window of the virtual server.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::Value;

const PATIENCE: Duration = Duration::from_secs(20);

/// A program this test started, stopped when the test ends, however it
/// ends.
struct Started(Child);

impl Drop for Started {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

/// Starts the registry of the accessibility bus of this session by hand,
/// where the machine has it and one is not started on demand (some
/// distributions start it through the user's systemd, which a private
/// session bus does not have). None where there is nothing to start.
fn registry() -> Option<Started> {
    let asked = Command::new("gdbus")
        .args(["call", "--session", "--dest", "org.a11y.Bus"])
        .args([
            "--object-path",
            "/org/a11y/bus",
            "--method",
            "org.a11y.Bus.GetAddress",
        ])
        .output()
        .ok()?;
    let said = String::from_utf8_lossy(&asked.stdout).into_owned();
    let address = said.split('\'').nth(1)?.to_owned();
    let program = [
        "/usr/libexec/at-spi2-registryd",
        "/usr/lib/at-spi2-registryd",
    ]
    .into_iter()
    .find(|path| Path::new(path).exists())?;
    let started = Command::new(program)
        .arg("--use-gnome-session")
        .env("AT_SPI_BUS_ADDRESS", address)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    // A fresh session has the switch for accessibility off, as a desktop
    // that has not turned it on does.
    _ = Command::new("gdbus")
        .args(["call", "--session", "--dest", "org.a11y.Bus"])
        .args(["--object-path", "/org/a11y/bus"])
        .args(["--method", "org.freedesktop.DBus.Properties.Set"])
        .args(["org.a11y.Status", "IsEnabled", "<true>"])
        .output();
    // It names itself on the bus a moment after it starts.
    sleep(Duration::from_millis(500));
    started.ok().map(Started)
}

/// What `offhand doctor` ended with, and what `--json` of it says.
fn doctor() -> (Option<i32>, String, Value) {
    let config = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/empty.toml");
    let run = |json: bool| {
        Command::new(env!("CARGO_BIN_EXE_offhand"))
            // The person's session may set it, and then it is the report.
            .env_remove("NO_AT_BRIDGE")
            .arg("doctor")
            .args(json.then_some("--json"))
            .arg("--config")
            .arg(&config)
            .output()
            .expect("the offhand binary runs")
    };
    let (text, json) = (run(false), run(true));
    assert_eq!(text.status.code(), json.status.code());
    let printed = serde_json::from_slice(&json.stdout).expect("one JSON object");
    (
        text.status.code(),
        String::from_utf8_lossy(&text.stdout).into_owned(),
        printed,
    )
}

/// The status of the check `name` in the JSON report.
fn status(report: &Value, name: &str) -> String {
    let checks = report["data"]["checks"].as_array().expect("checks");
    let check = checks.iter().find(|check| check["name"] == name);
    check.expect(name)["status"]
        .as_str()
        .expect("a status")
        .to_owned()
}

#[test]
#[ignore = "starts a window manager on the X display"]
fn doctor_reports_the_window_manager_and_ends_with_zero_when_nothing_is_wrong() {
    let _registry = registry();
    let (code, text, json) = doctor();
    println!("RAN: without a window manager:\n{text}");
    assert_eq!(code, Some(1));
    assert_eq!(status(&json, "window list"), "problem");
    assert_eq!(json["data"]["problems"], 1, "{text}");
    for name in [
        "drive input",
        "the person's own input",
        "stop key",
        "xwayland",
    ] {
        assert_eq!(status(&json, name), "ok", "{name}: {text}");
    }
    assert!(text.contains("`offhand windows` and window lines are unsupported"));
    assert!(text.contains("_NET_SUPPORTING_WM_CHECK"), "{text}");

    // A window manager that names itself and publishes no list: that is
    // another problem than none, and says so.
    let root = |args: &[&str]| {
        let done = Command::new("xprop").arg("-root").args(args).output();
        assert!(done.expect("xprop runs").status.success(), "{args:?}");
    };
    let check = "_NET_SUPPORTING_WM_CHECK";
    root(&["-f", check, "32c", "-set", check, "1"]);
    let (code, text, json) = doctor();
    root(&["-remove", check]);
    println!("RAN: a window manager that names itself and lists nothing:\n{text}");
    assert_eq!(code, Some(1));
    assert_eq!(status(&json, "window list"), "problem");
    assert!(text.contains("publishes no list of its windows (_NET_CLIENT_LIST)"));

    let manager = Command::new("openbox")
        .env("GDK_BACKEND", "x11")
        .env_remove("WAYLAND_DISPLAY")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("openbox starts");
    let _manager = Started(manager);
    let deadline = Instant::now() + PATIENCE;
    let mut report = doctor();
    while report.0 != Some(0) && Instant::now() < deadline {
        sleep(Duration::from_millis(100));
        report = doctor();
    }
    let (code, text, json) = report;
    println!("RAN: with openbox:\n{text}");
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(json["data"]["problems"], 0);
    assert_eq!(json["data"]["unknown"], 0);
    assert!(text.ends_with("no problems found\n"));
}
