//! Agents that ask at the same moment. Each is a thread with files of its
//! own, and a lock is of the open file and not of the process, so they
//! stand to each other as processes do.

use std::fs::{self, File};
use std::sync::Barrier;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use super::State;
use super::claim::door;
use super::fixtures::Folder;
use super::list::stop;
use crate::platform::{MadeBy, WindowHandle};

const WINDOW: WindowHandle = WindowHandle(103);

#[test]
fn of_agents_that_claim_a_window_at_once_one_gets_it() {
    const AGENTS: usize = 4;
    let folder = Folder::new("race");
    for round in 0..25 {
        let (start, end) = (Barrier::new(AGENTS), Barrier::new(AGENTS));
        let got = AtomicUsize::new(0);
        thread::scope(|scope| {
            for _ in 0..AGENTS {
                scope.spawn(|| {
                    let seat = folder.agent("a");
                    start.wait();
                    if seat
                        .claim(None, WINDOW, &mut |_| Ok(Vec::new()), &mut |_| {
                            MadeBy::Unknown
                        })
                        .is_ok()
                    {
                        got.fetch_add(1, Ordering::SeqCst);
                    }
                    // Nobody leaves before everybody has asked.
                    end.wait();
                });
            }
        });
        assert_eq!(got.into_inner(), 1, "round {round}");
    }
}

/// Claims `WINDOW` by hand up to the worst moment: the lock file is open
/// and not locked yet. There another agent does `meanwhile`, which removes
/// the files of that window when it does not wait at the door. Then this
/// claim goes on, and says whether it got the lock, which it returns.
fn claim_across(folder: &Folder, meanwhile: impl FnOnce() + Send) -> Option<File> {
    let files = folder.files();
    let path = folder.path().join(format!("window-{}.lock", WINDOW.0));
    thread::scope(|scope| {
        let door = door(&files).unwrap();
        let lock = files.lock(&path).unwrap();
        let other = scope.spawn(meanwhile);
        // Time for the other to be done, if nothing holds it up.
        thread::sleep(Duration::from_millis(150));
        let got = lock.try_lock().is_ok();
        drop(door);
        other.join().unwrap();
        got.then_some(lock)
    })
}

/// Whether one more agent of `folder` gets `WINDOW`.
fn is_free(folder: &Folder) -> bool {
    let seat = folder.agent("late");
    seat.claim(None, WINDOW, &mut |_| Ok(Vec::new()), &mut |_| {
        MadeBy::Unknown
    })
    .is_ok()
}

#[test]
fn a_claim_and_a_release_at_once_leave_the_window_to_one() {
    let folder = Folder::new("release");
    let (claimed, go) = (Barrier::new(2), Barrier::new(2));
    thread::scope(|scope| {
        let leaves = scope.spawn(|| {
            let seat = folder.agent("leaves");
            let had_it = seat
                .claim(None, WINDOW, &mut |_| Ok(Vec::new()), &mut |_| {
                    MadeBy::Unknown
                })
                .is_ok();
            claimed.wait();
            go.wait();
            drop(seat);
            had_it
        });
        claimed.wait();
        let got = claim_across(&folder, || {
            go.wait();
            assert!(leaves.join().unwrap());
        });
        // It was not free yet, and else nobody else would get it now.
        assert_eq!(is_free(&folder), got.is_none());
    });
}

#[test]
fn a_claim_and_the_removal_of_a_dead_agents_files_at_once_leave_the_window_to_one() {
    let folder = Folder::new("leftover");
    for kind in ["lock", "json"] {
        let name = format!("window-{}.{kind}", WINDOW.0);
        fs::write(folder.path().join(name), "").unwrap();
    }
    let got = claim_across(&folder, || {
        // A claim removes what is left of every other window.
        let seat = folder.agent("clears");
        let other = WindowHandle(WINDOW.0 + 1);
        seat.claim(None, other, &mut |_| Ok(Vec::new()), &mut |_| {
            MadeBy::Unknown
        })
        .unwrap();
    });
    assert!(got.is_some(), "a dead agent's claim is free");
    assert!(!is_free(&folder), "two agents have the window");
}

#[test]
fn the_window_of_an_agent_that_is_stopped_is_taken_only_once_it_acts_no_more() {
    let folder = Folder::new("takeover");
    for round in 0..25 {
        let (acts, start) = (AtomicBool::new(false), Barrier::new(2));
        let both = AtomicBool::new(false);
        thread::scope(|scope| {
            scope.spawn(|| {
                let seat = folder.agent("stopped");
                seat.claim(None, WINDOW, &mut |_| Ok(Vec::new()), &mut |_| {
                    MadeBy::Unknown
                })
                .unwrap();
                start.wait();
                // Batch after batch, as a session runs them, till the stop.
                loop {
                    seat.working().unwrap();
                    if seat.stop_asked() {
                        break;
                    }
                    acts.store(true, Ordering::SeqCst);
                    thread::sleep(Duration::from_micros(300));
                    acts.store(false, Ordering::SeqCst);
                    seat.rests(State::Ready);
                }
                // Like a session that hangs here, it lets go of nothing.
                start.wait();
            });
            scope.spawn(|| {
                start.wait();
                let seat = folder.agent("next");
                stop(&folder.files(), Some(1)).unwrap();
                for _ in 0..200 {
                    if seat
                        .claim(None, WINDOW, &mut |_| Ok(Vec::new()), &mut |_| {
                            MadeBy::Unknown
                        })
                        .is_ok()
                    {
                        for _ in 0..20 {
                            both.fetch_or(acts.load(Ordering::SeqCst), Ordering::SeqCst);
                            thread::sleep(Duration::from_micros(100));
                        }
                        break;
                    }
                }
                start.wait();
            });
        });
        assert!(!both.into_inner(), "round {round}: two act");
    }
}
