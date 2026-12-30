//! An app that allows one copy of itself and hands a second start over to
//! the copy that runs, which the person has open when an agent on a desktop
//! of its own asks for it. Part of `own_kinds`.
//!
//! The app is Task Manager, which Windows ships. The test starts one on the
//! person's desktop, where it shows for some seconds, and starts a second
//! there to see that it is an app of one copy on this computer. Then `open`
//! is asked for it on a desktop of offhand's own. Where that opens none, the
//! test starts one there itself, as any program may, in a job of its own, to
//! see what Windows and the app make of such a start: that part is not
//! offhand's doing. It ends only what it started. It needs a test that runs
//! as administrator, as on GitHub's runner, and that no Task Manager is open.

use std::path::PathBuf;
use std::process::{Child, Command};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::ErrorCode;
use offhand_core::platform::{OpenTarget, Platform, Window};
use offhand_windows::WindowsPlatform;

use crate::own_browser_edge::{Job, start};
use crate::own_desk::{in_front, on_the_persons_desktop, runs, wait_for};

/// What `open` is given, and what the app's windows are listed under.
const NAME: &str = "Task Manager";
const APP: &str = "taskmgr";

/// One that the test started as the person would, ended when dropped.
struct Theirs(Child);

impl Drop for Theirs {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

fn program() -> PathBuf {
    let system = std::env::var_os("SystemRoot").expect("Windows has a folder");
    PathBuf::from(system).join("System32/Taskmgr.exe")
}

/// How many apps called as Task Manager is have a window on the person's
/// desktop.
fn the_persons() -> usize {
    on_the_persons_desktop(|| {
        let person = WindowsPlatform::new(Duration::from_secs(5));
        let apps = person.expect("UI Automation starts").apps();
        let apps = apps.expect("the person's apps are listed").into_iter();
        apps.filter(|app| app.name.eq_ignore_ascii_case(APP))
            .count()
    })
}

/// Prints where the app's windows are `when`, once one that was to come had
/// time to, and what offhand has to say beside its answer.
fn seen(own: &mut WindowsPlatform, when: &str, front: (usize, u32)) {
    sleep(Duration::from_millis(1500));
    let apps = |windows: Vec<Window>| windows.into_iter().map(|one| one.app).collect::<Vec<_>>();
    let there = own.windows().map(apps);
    println!(
        "MEASURED: {when}: windows on the agent's own desktop, each by its app: {there:?}; apps \
         called {APP} with a window on the person's desktop: {}; the person's window in front is \
         the one it was: {}; offhand's notes: {:?}",
        the_persons(),
        in_front() == front,
        own.notes()
    );
}

#[test]
#[ignore = "starts Task Manager on the real desktop, makes a desktop of its own and asks for a second one there"]
fn an_app_of_one_copy_that_the_person_has_open_is_asked_for_there() {
    if the_persons() != 0 {
        println!("NOT VERIFIED: a {NAME} is open already, and the test ends only what it started");
        return;
    }
    asked_for();
    // The tests after this one get the desktop it found.
    if wait_for(|| (the_persons() == 0).then_some(())).is_none() {
        println!(
            "NOT VERIFIED: a {NAME} still has a window on the person's desktop after the test \
             ended the one it started"
        );
    }
}

fn asked_for() {
    let started = |what: &str| match Command::new(program()).spawn() {
        Ok(theirs) => Some(Theirs(theirs)),
        Err(why) => {
            println!(
                "NOT VERIFIED: the test could not start {what} {NAME} on the person's desktop, \
                 which takes a test that runs as administrator: {why}"
            );
            None
        }
    };
    let Some(_theirs) = started("a") else {
        return;
    };
    let shows = || (the_persons() == 1).then_some(());
    if wait_for(shows).or_else(|| wait_for(shows)).is_none() {
        println!("NOT VERIFIED: {NAME} showed no window on the person's desktop");
        return;
    }

    // Whether it is an app of one copy here: a second start, as the person's.
    let Some(mut second) = started("a second") else {
        return;
    };
    let handed = wait_for(|| second.0.try_wait().ok().flatten()).is_some();
    let copies = the_persons();
    drop(second);
    println!(
        "MEASURED: a second {NAME} started on the person's desktop ended by itself: {handed}; \
         apps called {APP} with a window there after it: {copies}"
    );
    if !handed || copies != 1 {
        println!(
            "NOT VERIFIED: {NAME} is no app of one copy on this computer, so nothing was asked \
             of offhand"
        );
        return;
    }

    let front = in_front();
    let mut own = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let began = Instant::now();
    let opened = own.open(&OpenTarget::App(NAME.to_owned()), 10);
    let took = began.elapsed();
    let line = format!("`open \"{NAME}\"` on the agent's own desktop");
    match &opened {
        Ok(()) => println!("RAN: {line} said after {took:.1?} that it opened"),
        Err(error) if error.code == ErrorCode::Refused => {
            println!("REFUSED: {line} after {took:.1?}: {error}");
        }
        Err(error) => {
            let code = error.code.as_str();
            println!("NOT VERIFIED: {line} ended after {took:.1?} with {code}: {error}");
        }
    }
    seen(&mut own, "after that line", front);
    if opened.is_ok() {
        return;
    }

    // What becomes of such a start, which the test makes and offhand did not.
    let job = Job::new();
    let desktop = own.own_desktop().expect("it has one").to_owned();
    let pid = match start(&job, &desktop, &program(), "") {
        Ok(pid) => pid,
        Err(why) => {
            println!("NOT VERIFIED: the test could not start {NAME} there itself: {why}");
            return;
        }
    };
    let began = Instant::now();
    let ended = loop {
        if !runs(pid) {
            break Some(began.elapsed());
        }
        if began.elapsed() > Duration::from_secs(4) {
            break None;
        }
        sleep(Duration::from_millis(200));
    };
    let went = ended.map_or_else(
        || "still ran four seconds later".to_owned(),
        |after| format!("ended by itself within {after:.1?}"),
    );
    let when = format!(
        "after a start on the agent's own desktop that the test made itself, whose process {went}"
    );
    seen(&mut own, &when, front);
    drop(job);
}
