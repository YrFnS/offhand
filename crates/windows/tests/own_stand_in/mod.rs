//! A window of a stand-in on a desktop of offhand's own, for the tests of
//! what an app's handler does to a call. The stand-in is a copy of the test
//! program under another file name (offhand reads no window of its own
//! program), which runs the test `stand_in_window` alone and joins the
//! desktop the test made before it makes a window, titled "stand-in".
//! Nothing comes onto the person's screen, and nothing posts input.

use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use offhand_core::error::Error;
use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, ElementHandle, Platform, WindowHandle};
use offhand_windows::WindowsPlatform;
use windows::Win32::System::StationsAndDesktops::{
    DESKTOP_CONTROL_FLAGS, DESKTOP_CREATEWINDOW, DESKTOP_ENUMERATE, DESKTOP_READOBJECTS,
    DESKTOP_WRITEOBJECTS, OpenDesktopW, SetThreadDesktop,
};
use windows::core::HSTRING;

use crate::own_desk::{desktops, find, in_front, runs, wait_for};

/// Set for the copy that is the stand-in: the desktop it goes to.
const DESKTOP: &str = "OFFHAND_TEST_MODAL_DESKTOP";
/// What `limits.request_millis` is by default.
pub const REQUEST: Duration = Duration::from_millis(3000);

/// Puts the thread of the stand-in on the desktop its test made, before it
/// has any window. False in every other run of the program: nothing is made.
pub fn joins() -> bool {
    let Ok(desktop) = std::env::var(DESKTOP) else {
        return false;
    };
    let rights = DESKTOP_CREATEWINDOW.0
        | DESKTOP_READOBJECTS.0
        | DESKTOP_WRITEOBJECTS.0
        | DESKTOP_ENUMERATE.0;
    // SAFETY: the name is a string that outlives the call.
    let desktop = unsafe {
        OpenDesktopW(
            &HSTRING::from(desktop),
            DESKTOP_CONTROL_FLAGS(0),
            false,
            rights,
        )
    }
    .expect("the test's desktop opens");
    // Before any window: should this fail, none is made anywhere.
    // SAFETY: the handle is open, and this thread has no window or hook.
    unsafe { SetThreadDesktop(desktop) }.expect("this thread goes to it");
    true
}

/// The file that wakes the stand-in whose program is `program`.
fn flag(program: &Path) -> PathBuf {
    program.with_extension("wake")
}

/// What a handler of the stand-in does to take no message: it waits here
/// until its test wakes it (`Desk::wake`), for `most` at the longest.
pub fn sleeps(most: Duration) {
    let flag = flag(&std::env::current_exe().expect("this program has a path"));
    let started = Instant::now();
    while !flag.exists() && started.elapsed() < most {
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub type Said = Result<(), Error>;

/// The stand-in process, ended and its program file removed when dropped.
struct StandIn {
    process: Child,
    program: PathBuf,
}

impl Drop for StandIn {
    fn drop(&mut self) {
        _ = self.process.kill();
        _ = self.process.wait();
        _ = std::fs::remove_file(&self.program);
        _ = std::fs::remove_file(flag(&self.program));
    }
}

/// A platform on a desktop of its own, with the stand-in's window there.
pub struct Desk {
    // Before the platform, so that it ends before the desktop is closed.
    stand_in: StandIn,
    pub platform: WindowsPlatform,
    pub window: WindowHandle,
    front: (usize, u32),
}

impl Desk {
    pub fn new() -> Self {
        let front = in_front();
        let mut platform = WindowsPlatform::on_own_desktop(REQUEST)
            .expect("Windows makes a desktop and UI Automation starts");
        let desktop = platform.own_desktop().expect("it has one").to_owned();
        let this = std::env::current_exe().expect("this program has a path");
        let program =
            std::env::temp_dir().join(format!("offhand-modal-stand-in-{}.exe", std::process::id()));
        std::fs::copy(this, &program).expect("the program is copied");
        let process = Command::new(&program)
            .args(["--ignored", "--exact", "stand_in_window", "--nocapture"])
            .env(DESKTOP, desktop)
            .spawn()
            .expect("the copy starts");
        let stand_in = StandIn { process, program };
        let window = wait_for(|| {
            let windows = platform.windows().expect("the desktop's windows");
            let found = windows.into_iter().find(|w| w.title == "stand-in");
            found.map(|w| w.handle)
        });
        let window = window.expect("the stand-in shows its window");
        Self {
            stand_in,
            platform,
            window,
            front,
        }
    }

    /// Ends what the stand-in `sleeps` in.
    pub fn wake(&self) {
        std::fs::write(flag(&self.stand_in.program), []).expect("the flag is written");
    }

    pub fn element(&mut self, window: WindowHandle, role: Role, name: &str) -> ElementHandle {
        let found = wait_for(|| {
            let root = self.platform.snapshot(window).ok()?;
            Some(find(&root, role, name).handle)
        });
        found.expect("the window is read")
    }

    /// Acts on the element, and prints how long that took and what it said.
    pub fn act(&mut self, role: Role, name: &str, action: &ElementAction) -> (Duration, Said) {
        let element = self.element(self.window, role, name);
        let started = Instant::now();
        let said = self.platform.act(element, action);
        let took = started.elapsed();
        let code = said
            .as_ref()
            .map_err(|e| (e.code.as_str(), e.message.as_str()));
        let millis = took.as_secs_f64() * 1000.0;
        println!("{action:?} on {role:?} {name:?}: {millis:.1} ms, {code:?}");
        (took, said)
    }

    /// Acts, waits for the box the handler opens and closes it with OK.
    pub fn opens_a_box(
        &mut self,
        role: Role,
        name: &str,
        action: &ElementAction,
    ) -> (Duration, Said) {
        assert_eq!(self.owned(), []);
        let acted = self.act(role, name, action);
        let started = Instant::now();
        let owned = wait_for(|| Some(self.owned()).filter(|owned| !owned.is_empty()));
        let owned = owned.expect("the box is open");
        let millis = started.elapsed().as_secs_f64() * 1000.0;
        println!("  the box was there {millis:.1} ms after the call returned");
        let ok = self.element(owned[0], Role::Button, "OK");
        let closed = self.platform.act(ok, &ElementAction::Press);
        assert_eq!(closed, Ok(()));
        let gone = wait_for(|| self.owned().is_empty().then_some(()));
        assert!(gone.is_some(), "the box stayed");
        acted
    }

    fn owned(&mut self) -> Vec<WindowHandle> {
        let owned = self.platform.owned(self.window);
        owned.expect("Windows lists what the window owns")
    }

    /// Ends the stand-in and the desktop, and holds that both are gone and
    /// that nothing of the stand-in came to the person.
    pub fn end(self) {
        let pid = self.stand_in.process.id();
        let name = self.platform.own_desktop().expect("it has one").to_owned();
        let now = in_front();
        assert_ne!(now.1, pid, "the stand-in came to the front");
        println!("front window unchanged: {}", now == self.front);
        drop(self.stand_in);
        drop(self.platform);
        assert!(wait_for(|| (!runs(pid)).then_some(())).is_some());
        assert!(wait_for(|| (!desktops().contains(&name)).then_some(())).is_some());
    }
}
