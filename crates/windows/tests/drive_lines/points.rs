//! The cases of `drive_lines.rs` whose line clicks a pixel of a picture (the
//! seventh item of issue 214). None had been posted on a real desktop.
//!
//! Each is a drive session of its own and one batch, and prints one line:
//! `RAN`, or `REFUSED` with the words its line was stopped with, where the
//! session refuses it, would have asked a person, or says that its picture
//! is old. Both say what the window told meanwhile and where the pointer is
//! afterwards. Nothing is held of these lines: they say what happened.
//!
//! 1. a click on the pixel of a button, "Plum", and the same in a session
//!    whose risk rules hold the word `plum` beside the default ones;
//! 2. a click on a pixel where the app names nothing but its window, and the
//!    same in a session whose rules hold words of the window's title;
//! 3. a click on a pixel of a picture made smaller than the window. The
//!    picture is taken for this, as a caller's is, and no pixel is kept;
//! 4. a click after the window was moved by no line of the session, as a
//!    person moves it, after a `window move` of the session's own, and after
//!    it was resized by no line of the session, which is undone;
//! 5. a click on a pixel that a window of another program covers: one that
//!    Windows PowerShell shows over the pad and keeps above every other,
//!    stopped when the case ends, however it ends.
//!
//! A drag between two pixels is the first case of `drive_lines.rs`.

use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

use offhand_core::actions::WindowChange;
use offhand_core::error::ErrorCode;
use offhand_core::perception::{Bounds, Screenshot};
use offhand_core::platform::{CaptureTarget, Platform};
use offhand_core::session::Session;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

use super::common::{all, wait_for, windows};
use super::{Desk, Look, pointer, written};

/// The longer side of the picture of case 3, in pixels: less than half of
/// the window's.
const SIDE: u32 = 300;
const MIDDLE: (u32, u32) = (50, 50);
/// From the pad, a place right of it where the form has no control.
const BARE: (u32, u32) = (180, 50);

/// The window of case 5. It fills the rectangle `$x`, `$y`, `$w`, `$h`.
const COVER: &str = "Add-Type -AssemblyName System.Windows.Forms; \
    $form = New-Object Windows.Forms.Form -Property @{ Text = 'offhand cover'; \
    StartPosition = 'Manual'; FormBorderStyle = 'None'; TopMost = $true }; \
    $form.SetBounds($x, $y, $w, $h); [Windows.Forms.Application]::Run($form)";

/// The process that shows the covering window, stopped when the case ends.
struct Cover(Child);

impl Drop for Cover {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

/// The lines of a case, and what its printed line says of how it was set.
/// None when it could not be set, which the case has printed.
type Set = Option<(String, String)>;

/// The pixel of the picture that is `right` and `down` hundredths of the way
/// across the element called `name`, as a line writes it, and the screen
/// point in the middle of that pixel.
fn aim(look: &Look, name: &str, (right, down): (u32, u32)) -> (String, (i32, i32)) {
    let at = look.element(name).bounds.expect("it has a place on screen");
    let of = look.shown;
    let along = |(start, size, share): (i32, u32, u32), (from, points, pixels): (i32, u32, u32)| {
        let point = i64::from(start) - i64::from(from) + i64::from(size * share / 100);
        let pixel = point * i64::from(pixels) / i64::from(points);
        u32::try_from(pixel).expect("the place is in the picture")
    };
    let x = along(
        (at.x, at.width, right),
        (of.bounds.x, of.bounds.width, of.width),
    );
    let y = along(
        (at.y, at.height, down),
        (of.bounds.y, of.bounds.height, of.height),
    );
    let middle = of.point(x, y).expect("the picture has the pixel");
    (format!("{x},{y}"), middle)
}

/// A click on the pixel `shares` of the way across the element `name`.
fn click(
    name: &'static str,
    shares: (u32, u32),
) -> impl FnOnce(&mut Desk, &mut Session, &mut Look) -> Set {
    move |_, _, look| {
        let (pixel, point) = aim(look, name, shares);
        let how = format!("the pixel is the point {point:?}");
        Some((format!("click {pixel}"), how))
    }
}

impl Desk {
    /// What the window told after the first `before` bytes of its line, a
    /// moment after a line that may have told nothing.
    pub(super) fn since(&mut self, before: usize) -> String {
        sleep(Duration::from_millis(300));
        let told = self.told();
        let news = told.get(before..).unwrap_or(&told).trim();
        let news = if news.is_empty() { "nothing" } else { news };
        news.to_owned()
    }

    /// One case: a session whose risk rules hold `words` beside the default
    /// ones, the lines `set` makes of a look at the window, and what came of
    /// them. `set` may change the window or the picture first.
    fn pointed(
        &mut self,
        case: &str,
        words: &[&str],
        set: impl FnOnce(&mut Self, &mut Session, &mut Look) -> Set,
    ) {
        self.words = words.iter().map(|word| (*word).to_owned()).collect();
        let Some(mut session) = self.begin(case) else {
            return;
        };
        let before = self.told().len();
        let mut look = self.look(&mut session);
        let Some((lines, how)) = set(self, &mut session, &mut look) else {
            return;
        };
        let stopped = self.run(&mut session, look.number, &lines);
        let by_design = [
            ErrorCode::Refused,
            ErrorCode::NeedsConfirm,
            ErrorCode::StaleRef,
        ];
        let (said, answer) = match &stopped {
            None => {
                // What a line that ran did comes within a moment.
                _ = wait_for(|| (self.told().len() > before).then_some(()));
                ("RAN", "ran".to_owned())
            }
            Some(error) if by_design.contains(&error.code) => {
                let code = error.code.as_str();
                ("REFUSED", format!("stopped with {code}: {error}"))
            }
            Some(error) => {
                let code = error.code.as_str();
                ("NOT VERIFIED", format!("stopped with {code}: {error}"))
            }
        };
        let (told, at) = (self.since(before), pointer());
        let paused = if session.paused() {
            "; the session is paused now"
        } else {
            ""
        };
        let line = written(&lines);
        println!(
            "{said}: {case}: `{line}` {answer}; the window told {told}; the pointer is at {at:?}; \
             {how}{paused}"
        );
    }

    /// A click on the pad after `change` was asked of the window by no line
    /// of the session, as when a person moves or resizes it.
    fn changed(&mut self, case: &str, change: impl FnOnce(Bounds) -> WindowChange) {
        self.pointed(case, &[], |desk, session, look| {
            let (lines, how) = click("Pad", MIDDLE)(desk, session, look)?;
            let from = look.whole;
            let now = desk.platform.window(desk.window, Some(change(from)));
            let now = now.map(|placed| placed.bounds);
            if let Ok(now) = &now
                && *now != from
            {
                let how = format!(
                    "{how} as the picture showed it; after the picture the window was changed \
                     from {from:?} to {now:?}, by no line of the session"
                );
                return Some((lines, how));
            }
            println!(
                "NOT VERIFIED: {case}: the window was asked to change from {from:?} and reads \
                 {now:?}, so no line ran"
            );
            None
        });
    }

    /// Case 3.
    fn smaller(&mut self) {
        let case = "a click on a pixel of a picture made smaller";
        self.pointed(case, &[], |desk, session, look| {
            let taken = desk.platform.capture(CaptureTarget::Window(desk.window));
            let shot = match taken.and_then(|captured| Screenshot::new(captured, SIDE)) {
                Ok(shot) => shot,
                Err(error) => {
                    println!("NOT VERIFIED: {case}: no picture of the window was taken: {error}");
                    return None;
                }
            };
            let looked = look.shown.bounds;
            session.pictured(shot.shown());
            look.shown = shot.shown();
            let (lines, how) = click("Pad", MIDDLE)(desk, session, look)?;
            let (given, of) = (shot.captured, shot.bounds);
            let how = format!(
                "{how}; the picture is {} by {} pixels, made of the {} by {} that Windows gave, \
                 and shows {of:?} of the screen, where the session's own look has {looked:?}; \
                 the pad is at {:?}",
                shot.width,
                shot.height,
                given.0,
                given.1,
                look.element("Pad").bounds
            );
            Some((lines, how))
        });
    }

    /// Case 5.
    fn covered(&mut self) {
        let case = "a click on a pixel that a window of another program covers";
        let root = self.platform.snapshot(self.window);
        let root = root.expect("the window is read");
        let pad = all(&root).into_iter().find(|element| element.name == "Pad");
        let pad = pad.and_then(|pad| pad.bounds);
        let Bounds {
            x,
            y,
            width,
            height,
        } = pad.expect("the pad has a place on screen");
        let place = format!("$x = {x}; $y = {y}; $w = {width}; $h = {height}; ");
        let shown = Command::new("powershell.exe")
            .args(["-NoProfile", "-Command"])
            .arg(place + COVER)
            .creation_flags(CREATE_NO_WINDOW.0)
            .stdin(Stdio::null())
            .spawn();
        let _cover = Cover(shown.expect("Windows ships PowerShell"));
        let mut listed = || windows(&mut self.platform).into_iter();
        if wait_for(|| listed().find(|window| window.title == "offhand cover")).is_none() {
            println!("NOT VERIFIED: {case}: the covering window was not shown, so no line ran");
            return;
        }
        self.pointed(case, &[], |desk, _, look| {
            let (pixel, (x, y)) = aim(look, "Pad", MIDDLE);
            let shows = desk.platform.shows_at(desk.window, x, y);
            if shows != Ok(false) {
                println!(
                    "NOT VERIFIED: {case}: the covering window is not what shows at the point \
                     ({x}, {y}): the session's window shows there: {shows:?}; so no line ran"
                );
                return None;
            }
            let how = format!(
                "the pixel is the point ({x}, {y}), where the window of another program shows, \
                 above the session's, which is in front"
            );
            Some((format!("click {pixel}"), how))
        });
    }
}

/// The cases of this file, in its order.
pub fn pixels(desk: &mut Desk) {
    desk.pointed(
        "a click on the pixel of a button",
        &[],
        click("Plum", MIDDLE),
    );
    desk.pointed(
        "a click on the pixel of a button whose name has a risk word",
        &["plum"],
        click("Plum", MIDDLE),
    );
    desk.pointed(
        "a click on a pixel where the app names only its window",
        &[],
        click("Pad", BARE),
    );
    desk.pointed(
        "a click on such a pixel of a window whose title has a risk word",
        &["drive lines"],
        click("Pad", BARE),
    );
    desk.smaller();
    desk.changed("a click after the window was moved by another", |at| {
        WindowChange::Move {
            x: at.x + 60,
            y: at.y + 40,
        }
    });
    let case = "a click after a `window move` of the session's own";
    desk.pointed(case, &[], |desk, session, look| {
        let (press, how) = click("Pad", MIDDLE)(desk, session, look)?;
        let (x, y) = (look.whole.x + 30, look.whole.y + 20);
        Some((format!("window move {x},{y}\n{press}"), how))
    });
    let was = desk.platform.window(desk.window, None);
    desk.changed("a click after the window was resized by another", |at| {
        WindowChange::Resize {
            width: at.width - 40,
            height: at.height - 30,
        }
    });
    // The window is the test's own, and the cases after this read it anew.
    if let Ok(was) = was.map(|placed| placed.bounds) {
        let (width, height) = (was.width, was.height);
        let back = WindowChange::Resize { width, height };
        _ = desk.platform.window(desk.window, Some(back));
    }
    desk.covered();
}
