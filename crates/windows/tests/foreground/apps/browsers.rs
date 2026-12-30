//! A browser that is not Edge, for `items::browsers`: started on a profile
//! of its own, with its windows, which are those of its processes. Of a
//! window of those it reads the class and the title too, to tell the one
//! that shows the page and to say what the others are.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOTOWNER, GW_OWNER, GetAncestor, GetClassNameW, GetWindow, GetWindowTextW, IsWindowVisible,
};

use super::{
    PATIENCE, Started, Stop, fresh, of_the_folder, process, shown_of, top_level, wait_for,
};

/// The processes of the browser `image` that have `folder` in their command
/// line, which no other browser was given.
fn ids(image: &str, folder: &Path) -> Vec<u32> {
    let mut ours = of_the_folder(image, folder, "$_.ProcessId");
    let Ok(ours) = ours.stdout(Stdio::piped()).output() else {
        return Vec::new();
    };
    let ours = String::from_utf8_lossy(&ours.stdout).into_owned();
    let ids = ours.lines().filter_map(|id| id.trim().parse().ok());
    ids.collect()
}

/// A browser that is not Edge, `program`, on a profile of its own in a new
/// temporary folder, showing `page`. `arguments` is given the folder of the
/// profile, which is there and empty, and gives what the command line holds
/// before the page. It is started once one of its processes shows a window,
/// which is `window`: the process Firefox is started as starts another with
/// the same arguments and ends, so its processes are known by the folder in
/// their command line. Which of its windows shows the page is for
/// `Started::page` to tell. Each start has a folder of its own, so that one
/// an earlier start still holds is in nobody's way.
pub fn browser(
    program: &Path,
    page: &str,
    arguments: impl FnOnce(&Path) -> std::io::Result<Vec<String>>,
) -> Result<Started, String> {
    let image = program.file_name().unwrap_or_default();
    let image = image.to_string_lossy().into_owned();
    static STARTS: AtomicU32 = AtomicU32::new(0);
    let start = STARTS.fetch_add(1, Ordering::Relaxed);
    let folder = format!("offhand-foreground-{}-{start}-{image}", std::process::id());
    let folder = std::env::temp_dir().join(folder);
    let (file, profile) = (folder.join("page.html"), folder.join("profile"));
    fresh(&folder)?;
    let written = fs::create_dir(&profile).and_then(|()| fs::write(&file, page));
    let arguments = written.and_then(|()| arguments(&profile));
    let arguments = arguments.map_err(|_| "the temporary folder could not be written")?;
    let mut browser = Command::new(program);
    // A process of the browser's that outlived the test would hold open the
    // output it was handed down, and whoever reads that would wait for it.
    let none = Stdio::null;
    browser.stdin(none()).stdout(none()).stderr(none());
    let browser = browser.args(arguments).arg(&file).spawn();
    let browser = browser.map_err(|error| format!("it did not start: {error}"))?;
    // From here on, dropping this stops the browser and removes the folder.
    let mut started = Started {
        window: HWND::default(),
        stop: Stop::Browser(browser, image.clone(), folder.clone()),
    };
    let mut last: Vec<u32> = Vec::new();
    let shown = || {
        last = ids(&image, &folder);
        shown_of(&last)
    };
    let window = wait_for(2 * PATIENCE, shown);
    let none = || format!("none of its processes, {last:?} at last, showed a window within 30 s");
    started.window = window.ok_or_else(none)?;
    Ok(started)
}

impl Started {
    /// Every top-level window, shown or not, of the processes of a browser
    /// that `browser` started, as they are now. None for any other window.
    pub fn windows(&self) -> Vec<HWND> {
        let (image, folder) = match &self.stop {
            Stop::Browser(_, image, folder) => (image, folder),
            Stop::Child(_) | Stop::Calculator(_) => return Vec::new(),
        };
        let ids = ids(image, folder);
        let ours = |at: &HWND| ids.contains(&process(*at));
        top_level().into_iter().filter(ours).collect()
    }

    /// The window of the browser that is shown and whose title begins with
    /// `titled`, as that of the window that shows a page of that title does.
    pub fn page(&self, titled: &str) -> Option<HWND> {
        // SAFETY: a handle that names no window makes the call fail.
        let shown = |at: &HWND| unsafe { IsWindowVisible(*at) }.as_bool();
        let mut shown = self.windows().into_iter().filter(shown);
        shown.find(|at| title(*at).starts_with(titled))
    }
}

/// The other windows that are shown and that are of the process of `window`
/// or that `window` owns: where an app can put a list that it opens.
pub fn beside(window: HWND) -> Vec<HWND> {
    let ours = process(window);
    let beside = |at: &HWND| {
        // SAFETY: a handle that names no window makes each call fail.
        let (shown, owner) = unsafe { (IsWindowVisible(*at), GetAncestor(*at, GA_ROOTOWNER)) };
        *at != window && shown.as_bool() && (owner == window || process(*at) == ours)
    };
    top_level().into_iter().filter(beside).collect()
}

/// The title of a window of ours.
fn title(window: HWND) -> String {
    let mut title = [0_u16; 256];
    // SAFETY: the buffer is as long as it says, and a handle that names no
    // window makes the call answer 0.
    let length = unsafe { GetWindowTextW(window, &mut title) };
    String::from_utf16_lossy(&title[..usize::try_from(length).unwrap_or(0)])
}

/// A window of ours in words: its handle, class and title, whether it is
/// shown, the window that owns it, or 0, and its process.
pub fn told(window: HWND) -> String {
    let mut class = [0_u16; 128];
    // SAFETY: the buffer is as long as it says, and a handle that names no
    // window makes each call fail.
    let (length, shown, owner) = unsafe {
        let length = GetClassNameW(window, &mut class);
        let owner = GetWindow(window, GW_OWNER).unwrap_or_default();
        (length, IsWindowVisible(window).as_bool(), owner)
    };
    let class = String::from_utf16_lossy(&class[..usize::try_from(length).unwrap_or(0)]);
    format!(
        "{:#x} class {class:?} title {:?} shown {shown} owner {:#x} process {}",
        window.0 as usize,
        title(window),
        owner.0 as usize,
        process(window)
    )
}
