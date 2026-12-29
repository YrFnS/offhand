//! What the icon in the notification area asks of the window, with no icon
//! made: a test would put a real one on the desktop.

use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

use super::*;
use crate::run::End;

/// The agent whose Stop was pressed.
fn agent_2() -> AgentRow {
    AgentRow {
        number: "2".into(),
        id: "a20".into(),
        ..Default::default()
    }
}

/// The window as it is behind an icon. True once the program was told to
/// end.
fn behind_the_icon(fake: &Fake) -> (PanelWindow, Arc<Panel>, Arc<AtomicBool>) {
    let (window, panel) = asked(fake);
    let ended = Arc::<AtomicBool>::default();
    let told = ended.clone();
    panel.calls().tray = Some(Box::new(move || told.store(true, SeqCst)));
    (window, panel, ended)
}

fn in_sight(window: &PanelWindow) -> bool {
    window.window().is_visible()
}

#[test]
fn closing_behind_the_icon_hides_the_window_and_stops_nothing() {
    let fake = Fake::new("behind").says("run.hang", "");
    let (window, panel, ended) = behind_the_icon(&fake);
    let run = start(&window, &panel, "a task").expect("a task that was started");
    window.window().dispatch_event(WindowEvent::CloseRequested);
    assert!(!in_sight(&window) && !ended.load(SeqCst));
    // The task goes on, and nothing was asked of offhand.
    assert!(runs(&run) && panel.calls().task.is_some() && !panel.calls().leaving);
    assert_eq!(window.get_task_state(), TaskState::Running);
    thread::sleep(Duration::from_millis(300));
    let calls = fake.calls();
    assert!(calls.iter().all(|call| call == "run a task"), "{calls:?}");
    // The icon brings the window back, also from the taskbar.
    panel.show();
    assert!(in_sight(&window));
    window.window().set_minimized(true);
    panel.show();
    assert!(in_sight(&window) && !window.window().is_minimized());
    assert_eq!(offered(&window), [Some(false), Some(true)]);
}

#[test]
fn quit_of_the_icon_stops_the_task_first_and_then_ends_the_program() {
    let fake = Fake::new("quit").says("run.hang", "");
    let fake = fake.says("agents.out", &fake::list(&[]));
    let (window, panel, ended) = behind_the_icon(&fake);
    let run = start(&window, &panel, "a task").expect("a task that was started");
    window.hide().unwrap();
    panel.quit();
    // In sight, and nothing has ended yet.
    assert!(in_sight(&window) && !ended.load(SeqCst));
    assert_eq!(window.get_task_said(), "Stopping the task.");
    // The task is not in the list, so its program is ended.
    let end = run.0.end();
    assert!(run.0.ended_here() && !ended.load(SeqCst));
    panel.task_ended(&window, &run.0, end);
    assert!(!in_sight(&window) && ended.load(SeqCst));
}

#[test]
fn quit_of_the_icon_with_no_task_ends_the_program_at_once() {
    let fake = Fake::new("quit-idle");
    let (window, panel, ended) = behind_the_icon(&fake);
    panel.quit();
    assert!(!in_sight(&window) && ended.load(SeqCst));
    assert!(fake.calls().is_empty());
}

#[test]
fn a_quit_that_did_not_stop_the_task_ends_nothing_and_says_so_in_sight() {
    let fake = Fake::new("quit-failed").says("run.hang", "");
    let (window, panel, ended) = behind_the_icon(&fake);
    let run = start(&window, &panel, "a task").expect("a task that was started");
    panel.quit();
    assert!(panel.calls().leaving);
    // The person closes the window before the Stop has answered.
    window.window().dispatch_event(WindowEvent::CloseRequested);
    assert!(!in_sight(&window));
    panel.task_halted(&window, &run.0, Halt::LeftRunning);
    assert!(in_sight(&window) && !ended.load(SeqCst) && !panel.calls().leaving);
    assert_eq!(window.get_task_said(), "offhand did not stop the task.");
    assert_eq!(offered(&window), [Some(false), Some(true)]);
    // Nor does the end of the task end the program then.
    let task = run.0.clone();
    drop(run);
    panel.task_ended(&window, &task, task.end());
    assert!(in_sight(&window) && !ended.load(SeqCst));
}

#[test]
fn stop_all_of_the_icon_is_that_of_the_window_and_starts_nothing() {
    let fake = Fake::new("icon-stop-all").says("stop.out", r#"{"data":{"stopped":[2]}}"#);
    let (window, panel, ended) = behind_the_icon(&fake);
    window.hide().unwrap();
    panel.stop_all_unseen();
    for _ in 0..200 {
        if fake.calls().is_empty() {
            thread::sleep(Duration::from_millis(25));
        }
    }
    assert_eq!(fake.calls(), ["stop --all --json"]);
    // With no task and nothing that failed, the window stays where it is.
    panel.all_stopped(&window, Ok(1));
    assert!(!in_sight(&window) && !ended.load(SeqCst));
    assert_eq!(window.get_notice(), "1 agent was stopped.");
    assert!(panel.calls().task.is_none());
}

#[test]
fn a_stop_all_that_failed_is_told_in_sight() {
    let fake = Fake::new("icon-stop-failed");
    let (window, panel, _ended) = behind_the_icon(&fake);
    window.hide().unwrap();
    panel.all_stopped(&window, fake.offhand().stop_all());
    assert!(in_sight(&window));
    assert!(
        window
            .get_notice()
            .starts_with("It is not known which agents")
    );
}

#[test]
fn stop_all_of_the_icon_shows_the_window_that_has_a_task() {
    let fake = Fake::new("icon-stop-task").says("run.hang", "");
    let (window, panel, _ended) = behind_the_icon(&fake);
    let run = start(&window, &panel, "a task").expect("a task that was started");
    window.hide().unwrap();
    panel.stop_all_unseen();
    // The task is stopped in the window, by its own Stop.
    assert!(in_sight(&window) && runs(&run));
    assert_eq!(offered(&window), [Some(false), Some(true)]);
    // And the window says so, once Stop all has answered.
    panel.all_stopped(&window, Ok(0));
    assert_eq!(
        window.get_task_said(),
        "The task of this window still runs after Stop all. Press Stop task to stop it."
    );
    assert_eq!(offered(&window), [Some(false), Some(true)]);
}

#[test]
fn a_window_that_comes_back_takes_no_key_for_a_button() {
    let fake = Fake::new("came-back");
    let (window, panel, _ended) = behind_the_icon(&fake);
    // Started by the keyboard, and the task ends at once.
    at_start(&window);
    press(&window, Key::Return);
    ends(&window, &panel);
    // The keyboard is on Start as the window goes out of sight: closed
    // behind the icon, and to the taskbar.
    for closed in [true, false] {
        at_start(&window);
        if closed {
            window.window().dispatch_event(WindowEvent::CloseRequested);
            assert!(!in_sight(&window));
        } else {
            window.window().set_minimized(true);
        }
        // By the icon, or by itself for a Stop that failed.
        panel.show();
        press(&window, Key::Return);
        press(&window, Key::Space);
        assert!(panel.calls().task.is_none(), "closed: {closed}");
    }
    // From Start, where the keyboard was each time, Enter starts the task.
    at_start(&window);
    press(&window, Key::Return);
    ends(&window, &panel);
}

#[test]
fn quit_waits_for_the_stops_under_way_and_stays_when_one_failed() {
    let fake = Fake::new("quit-waits");
    let (window, panel, ended) = behind_the_icon(&fake);
    window.hide().unwrap();
    panel.stop_all();
    panel.quit();
    assert!(!ended.load(SeqCst) && panel.calls().leaving);
    // It failed: the program stays, and says so in sight.
    panel.all_stopped(&window, fake.offhand().stop_all());
    assert!(in_sight(&window) && !ended.load(SeqCst) && !panel.calls().leaving);
    assert!(
        window
            .get_notice()
            .starts_with("It is not known which agents")
    );
    // Two that stop: the program ends with the answer of the second.
    window.hide().unwrap();
    panel.stop_all();
    panel.stop(agent_2());
    panel.quit();
    panel.all_stopped(&window, Ok(1));
    assert!(!ended.load(SeqCst));
    panel.one_stopped(&window, &agent_2(), Ok(Stop::Stopped));
    assert!(ended.load(SeqCst) && !in_sight(&window));
}

#[test]
fn a_task_started_while_quit_waits_keeps_the_program() {
    let fake = Fake::new("quit-then-start");
    let (window, panel, ended) = behind_the_icon(&fake);
    panel.stop_all();
    panel.quit();
    assert!(panel.calls().leaving);
    // The person starts a task before the stop has answered.
    let _run = start(&window, &panel, "a task").expect("a task that was started");
    panel.all_stopped(&window, Ok(1));
    ends(&window, &panel);
    assert!(in_sight(&window) && !ended.load(SeqCst));
}

#[test]
fn a_stop_of_one_agent_that_failed_is_told_in_sight() {
    let fake = Fake::new("icon-stop-one");
    let (window, panel, _ended) = behind_the_icon(&fake);
    window.hide().unwrap();
    panel.one_stopped(&window, &agent_2(), Ok(Stop::Stopped));
    assert!(!in_sight(&window));
    panel.one_stopped(&window, &agent_2(), Ok(Stop::LeftRunning));
    assert!(in_sight(&window));
    assert_eq!(window.get_notice(), "offhand did not stop agent 2.");
}

#[test]
fn a_task_that_ended_badly_behind_the_icon_is_told_in_sight() {
    let fake = Fake::new("bad-end");
    let (window, panel, ended) = behind_the_icon(&fake);
    let ended_with = |code: &str| {
        window.show().unwrap();
        let run = start(&window, &panel, "a task").expect("a task that was started");
        window.hide().unwrap();
        let (code, said) = (code.into(), String::new());
        panel.task_ended(&window, &run.0, End { code, said });
    };
    // A good end stays quiet.
    ended_with("0");
    assert!(!in_sight(&window));
    ended_with("3");
    assert!(in_sight(&window) && !ended.load(SeqCst));
    assert_eq!(window.get_task_said(), "The task ended, exit code 3.");
}

#[test]
fn a_program_whose_icon_never_came_stops_its_task_before_it_ends() {
    let fake = Fake::new("no-icon").says("run.hang", "");
    let fake = fake.says("agents.out", &fake::list(&[]));
    let (window, panel, ended) = behind_the_icon(&fake);
    let run = start(&window, &panel, "a task").expect("a task that was started");
    window.window().dispatch_event(WindowEvent::CloseRequested);
    assert!(!in_sight(&window));
    // The event loop ends there only when no icon holds the program. It
    // goes on then, with the window back and the task being stopped.
    assert!(panel.goes_on());
    assert!(in_sight(&window) && !ended.load(SeqCst));
    assert_eq!(window.get_task_said(), "Stopping the task.");
    // As where there is no icon: closing stops first, and ends after.
    window.window().dispatch_event(WindowEvent::CloseRequested);
    assert!(in_sight(&window));
    let end = run.0.end();
    panel.task_ended(&window, &run.0, end);
    assert!(!in_sight(&window) && !panel.goes_on());
}

/// What Slint makes the icon of on Windows: an image it can read as pixels.
#[cfg(windows)]
#[test]
fn the_picture_of_the_icon_is_a_disc_with_a_square_in_it() {
    let picture = crate::panel::tray::picture();
    let pixels = picture.to_rgba8().expect("pixels");
    assert_eq!((pixels.width(), pixels.height()), (32, 32));
    let at = |x: usize, y: usize| pixels.as_slice()[y * 32 + x];
    let alpha = |x, y| at(x, y).a;
    // Clear at the corners, the square in the middle, the disc around it.
    assert_eq!(
        [alpha(0, 0), alpha(31, 31), alpha(16, 16), alpha(16, 2)],
        [0, 0, 255, 255]
    );
    assert_eq!((at(16, 16).r, at(16, 16).b), (255, 255));
    assert_eq!((at(16, 3).r, at(16, 3).b), (0x1f, 0xeb));
    assert_eq!(at(15, 15), at(16, 16));
}
