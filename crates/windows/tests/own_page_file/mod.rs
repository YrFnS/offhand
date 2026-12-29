//! A web page of a test, written to a file and shown by an Edge on a
//! desktop of offhand's own.

use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::Path;
use std::time::Duration;

use offhand_core::platform::{Platform, RawElement, Window, WindowHandle};
use offhand_windows::WindowsPlatform;

use crate::own_browser_edge::{Job, edge, outlived};
use crate::own_desk::probe::{front, step};
use crate::own_desk::{all, in_front, same_front, wait_for};

/// Shows `page`, whose title is `title` and whose last text is "the end",
/// and hands `run` the platform and the window once that text is read.
/// Whatever `run` does, Edge is ended and its folder removed, and the
/// person's window in front must be the one it was.
pub fn shown(page: &str, title: &str, run: impl FnOnce(WindowsPlatform, WindowHandle)) {
    listed(
        page,
        title,
        Duration::from_secs(5),
        |mut platform, window| {
            let ends = |root: RawElement| all(&root).iter().any(|text| text.name == "the end");
            let whole = wait_for(|| platform.snapshot(window).is_ok_and(ends).then_some(()));
            step(&format!(
                "the whole page is in the tree: {}",
                whole.is_some()
            ));
            whole.expect("the whole page is in the tree");
            run(platform, window);
        },
    );
}

/// The same as soon as Edge lists the window, before anything has read the
/// page. `timeout` is how long an app has for one request.
pub fn listed(
    page: &str,
    title: &str,
    timeout: Duration,
    run: impl FnOnce(WindowsPlatform, WindowHandle),
) {
    let front = in_front();
    step(&format!("start; in front: {}", self::front()));
    let name = format!("offhand-{}-{}", title.replace(' ', "-"), std::process::id());
    let folder = std::env::temp_dir().join(name);
    let job = Job::new();
    let ran = catch_unwind(AssertUnwindSafe(|| {
        let (platform, window) = opened(&job, &folder, page, title, timeout);
        run(platform, window);
    }));
    job.end();
    let left = outlived(&folder);
    step(&format!(
        "the test's part ended (failed: {}), Edge is ended, {left:?} are left",
        ran.is_err()
    ));
    assert_eq!(left, Some(0), "no Edge of the test is left");
    _ = wait_for(|| std::fs::remove_dir_all(&folder).ok());
    ran.unwrap_or_else(|failed| resume_unwind(failed));
    same_front(front);
}

fn opened(
    job: &Job,
    folder: &Path,
    page: &str,
    title: &str,
    timeout: Duration,
) -> (WindowsPlatform, WindowHandle) {
    let mut platform = WindowsPlatform::on_own_desktop(timeout)
        .expect("Windows makes a desktop and UI Automation starts");
    let name = platform.own_desktop().expect("it has a desktop").to_owned();
    std::fs::create_dir_all(folder).expect("the folder is made");
    let file = folder.join("page.html");
    std::fs::write(&file, page).expect("the page is written");
    let address = file.display().to_string().replace('\\', "/");
    let address = format!("file:///{}", address.replace(' ', "%20"));
    let started = edge(job, &name, folder, &address);
    step(&format!("on {name}, starting Edge said {started:?}"));
    started.expect("Edge starts on the desktop of its own");
    let is_it = |window: &Window| window.title.starts_with(title);
    let listed = (0..2).find_map(|_| wait_for(|| platform.windows().ok()?.into_iter().find(is_it)));
    let all = platform.windows().map(|all| {
        let said = |window: Window| (window.app, window.title, window.bounds);
        all.into_iter().map(said).collect::<Vec<_>>()
    });
    step(&format!("the desktop's windows are {all:?}"));
    let window = listed.expect("Edge shows the page").handle;
    (platform, window)
}
