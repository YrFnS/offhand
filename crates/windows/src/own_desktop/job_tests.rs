//! The jobs of the agent's own desktops: made, found by their name, and
//! what whoever finds one may do with it. No desktop is made, and the one
//! process put in a job is a copy of this test program, which shows nothing.

use std::os::windows::io::AsRawHandle;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::ErrorCode;
use windows::Win32::Foundation::{E_ACCESSDENIED, HANDLE};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, OpenJobObjectW,
};
use windows::core::{HSTRING, Owned};

use super::job::{Agents, apart, holds, make, open};

/// Set for the copy that waits.
const WAITS: &str = "OFFHAND_TEST_WAITS_IN_A_JOB";
/// How long it waits when nothing ends it.
const WAITED: Duration = Duration::from_secs(60);

/// A name no desktop has.
fn named(what: &str) -> String {
    format!("offhand-test-{what}-{}", std::process::id())
}

/// Not a test: what a copy of this program runs, until it is ended.
#[test]
#[ignore = "the stand-in another test starts"]
fn stand_in_that_waits_in_a_job() {
    if std::env::var_os(WAITS).is_some() {
        sleep(WAITED);
    }
}

/// Another offhand finds the job, sees what is in it and can do nothing
/// else, and the job still ends what it holds with its last handle.
#[test]
fn a_job_is_found_by_its_name_and_only_asked_what_it_holds() {
    let name = named("asked");
    let job = make(&name).expect("a job is made");
    let mut child = Command::new(std::env::current_exe().expect("this program has a path"))
        .args(["--ignored", "--exact"])
        .arg("own_desktop::job_tests::stand_in_that_waits_in_a_job")
        .env(WAITS, "1")
        .stdout(Stdio::null())
        .spawn()
        .expect("the copy starts");
    let process = HANDLE(child.as_raw_handle());
    let found = open(&name).expect("the job is found by its name");
    let agents = Agents(vec![found]);
    assert!(!agents.hold(process), "it is in the job before it was put");
    // SAFETY: both handles are open.
    unsafe { AssignProcessToJobObject(*job, process) }.expect("the copy joins the job");
    assert!(agents.hold(process) && holds(*job, process));

    // JOB_OBJECT_ASSIGN_PROCESS, JOB_OBJECT_TERMINATE and every right.
    for right in [1, 8, 0x001F_003F] {
        // SAFETY: the name ends in a zero and outlives the call.
        let opened = unsafe { OpenJobObjectW(right, false, &HSTRING::from(name.as_str())) };
        let denied = opened.expect_err("the job is only asked").code();
        assert_eq!(denied, E_ACCESSDENIED, "{right:x}");
    }

    // Whoever asks has a handle too: the end comes with the last of them.
    drop(job);
    let runs = child.try_wait().expect("the copy is asked");
    assert_eq!(runs, None, "it runs while another asks for its job");
    let asked = Instant::now();
    drop(agents);
    child.wait().expect("the copy ends with its job");
    assert!(asked.elapsed() < WAITED / 2, "the job ended it");
    assert!(
        open(&name).is_none(),
        "the job is gone with its last handle"
    );
}

/// A job that is there already is another program's: it could keep the apps
/// running when offhand ends.
#[test]
fn a_job_of_a_name_that_is_taken_is_not_used() {
    let name = named("taken");
    // SAFETY: the name ends in a zero and outlives the call, and the handle
    // is this test's own to close.
    let first = unsafe {
        let made = CreateJobObjectW(None, &HSTRING::from(name.as_str()));
        Owned::new(made.expect("another program makes it"))
    };
    let taken = make(&name).expect_err("there is one of that name");
    assert_eq!(taken.code, ErrorCode::Io);
    let said = &taken.message;
    assert!(said.contains("another program has a job called"), "{said}");
    // The next one is new, whatever error the last call left behind.
    let next = make(&apart(&name, 1)).expect("another name is free");
    drop((first, next));
    make(&name).expect("the name is free again");
}
