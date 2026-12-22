//! Agents that ask at the same moment. Each is a thread with files of its
//! own, and a lock is of the open file and not of the process, so they
//! stand to each other as processes do.

use std::sync::Barrier;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use super::State;
use super::fixtures::Folder;
use super::list::stop;
use crate::platform::WindowHandle;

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
                    if seat.claim(WINDOW, &mut |_| Ok(Vec::new())).is_ok() {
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

#[test]
fn the_window_of_an_agent_that_is_stopped_is_taken_only_once_it_acts_no_more() {
    let folder = Folder::new("takeover");
    for round in 0..25 {
        let (acts, start) = (AtomicBool::new(false), Barrier::new(2));
        let both = AtomicBool::new(false);
        thread::scope(|scope| {
            scope.spawn(|| {
                let seat = folder.agent("stopped");
                seat.claim(WINDOW, &mut |_| Ok(Vec::new())).unwrap();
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
                stop(folder.path(), Some(1)).unwrap();
                for _ in 0..200 {
                    if seat.claim(WINDOW, &mut |_| Ok(Vec::new())).is_ok() {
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
