//! The task the window starts: what Start gives offhand, and what the window
//! offers and says while the task runs and once it has ended.

use slint::CloseRequestResponse;

use super::*;
use crate::run::tests::Over;
use crate::run::{Halt, Run};
use crate::ui::TaskState;

/// The window with `fake` as its offhand. No call hands its answer back, as
/// there is no event loop.
fn asked(fake: &Fake) -> (PanelWindow, Arc<Panel>) {
    init_no_event_loop();
    let window = PanelWindow::new().unwrap();
    let panel = open(&window, fake.offhand());
    window.show().unwrap();
    (window, panel)
}

fn found(window: &PanelWindow, role: AccessibleRole, label: &str) -> ElementHandle {
    let found = window.root_element().query_descendants();
    let found = found.match_accessible_role(role);
    let found = found.match_accessible_label(label).find_first();
    found.unwrap_or_else(|| panic!("no `{label}`"))
}

/// Types `task` and presses Start. The task that this started, if any.
fn start(window: &PanelWindow, panel: &Arc<Panel>, task: &str) -> Option<Over> {
    found(window, AccessibleRole::TextInput, "Task").set_accessible_value(task);
    button(window, "Start task").mock_single_click(PointerEventButton::Left);
    panel.calls().task.clone().map(Over)
}

/// What offhand was started with by a press on Start with `task` typed,
/// after `set` has filled in the rest of the window.
fn started(test: &str, task: &str, set: impl Fn(&PanelWindow)) -> Vec<String> {
    let fake = Fake::new(test);
    let (window, panel) = asked(&fake);
    set(&window);
    let run = start(&window, &panel, task).expect("a task that was started");
    run.0.end();
    fake.arguments()
}

fn offered(window: &PanelWindow) -> [Option<bool>; 2] {
    ["Start task", "Stop task"].map(|label| button(window, label).accessible_enabled())
}

#[test]
fn start_without_a_task_starts_nothing() {
    let fake = Fake::new("no-task");
    let (window, panel) = asked(&fake);
    assert_eq!(offered(&window), [Some(false), Some(false)]);
    assert!(start(&window, &panel, "  ").is_none());
    assert!(fake.calls().is_empty());
    assert_eq!(window.get_task_state(), TaskState::Idle);
}

#[test]
fn enter_in_the_field_starts_nothing() {
    let fake = Fake::new("enter");
    let (window, panel) = asked(&fake);
    let field = found(&window, AccessibleRole::TextInput, "Task");
    field.set_accessible_value("a task");
    field.mock_single_click(PointerEventButton::Left);
    press(&window, Key::Return);
    assert!(panel.calls().task.is_none());
    // The field has the keys: a letter lands in it.
    press(&window, Key::Space);
    assert_ne!(field.accessible_value().as_deref(), Some("a task"));
}

#[test]
fn start_gives_offhand_the_task_as_one_argument_and_the_mode_as_its_option() {
    let said = started("mode", " write a note to Sam ", |window| {
        found(window, AccessibleRole::RadioButton, "drive").invoke_accessible_default_action();
    });
    assert_eq!(
        said,
        [r#"["run", "--mode", "drive", "write a note to Sam"]"#]
    );
}

#[test]
fn the_app_field_is_one_argument_of_its_option_and_no_mode_is_the_config_files() {
    let said = started("app", "open the list", |window| {
        found(window, AccessibleRole::TextInput, "App").set_accessible_value(" Character Map ");
    });
    assert_eq!(
        said,
        [r#"["run", "--app", "Character Map", "open the list"]"#]
    );
}

#[test]
fn a_task_that_begins_with_a_dash_stays_the_task() {
    let said = started("dash", "--mode drive", |_| {});
    assert_eq!(said, [r#"["run", " --mode drive"]"#]);
}

#[test]
fn while_a_task_runs_start_is_not_offered_and_stop_is() {
    let fake = Fake::new("runs").says("run.hang", "");
    let (window, panel) = asked(&fake);
    let run = start(&window, &panel, "a task").expect("a task that was started");
    assert_eq!(offered(&window), [Some(false), Some(true)]);
    assert_eq!(window.get_task_said(), "The task is running.");
    // A second Start starts no second task.
    window.invoke_start_task("another".into(), "".into(), "".into());
    let task = panel.calls().task.clone().expect("the task that runs");
    assert!(Arc::ptr_eq(&task, &run.0));
    drop(task);
    // Its program is ended here, to read all that was started.
    drop(run);
    thread::sleep(Duration::from_millis(300));
    assert!(!fake.calls().contains(&"run another".to_owned()));
}

#[test]
fn a_press_on_stop_stops_the_task() {
    let fake = Fake::new("stop").says("run.hang", "");
    let fake = fake.says("agents.out", &fake::list(&[]));
    let (window, panel) = asked(&fake);
    let run = start(&window, &panel, "a task").expect("a task that was started");
    button(&window, "Stop task").mock_single_click(PointerEventButton::Left);
    assert_eq!(offered(&window), [Some(false), Some(false)]);
    assert_eq!(window.get_task_said(), "Stopping the task.");
    // It is not in the list, so its program is ended.
    let end = run.0.end();
    assert!(end.code != "0" && run.0.ended_here());
    let lists = || {
        fake.calls()
            .iter()
            .filter(|call| *call == "agents --json")
            .count()
    };
    assert_eq!(lists(), 1);
    // The window says what it did, and reads the list again at once: an
    // agent that still works shows there.
    panel.task_ended(&window, &run.0, end);
    assert!(
        window
            .get_task_said()
            .ends_with("in the list above, with its own Stop.")
    );
    for _ in 0..200 {
        if lists() < 2 {
            thread::sleep(Duration::from_millis(25));
        }
    }
    assert_eq!(lists(), 2);
}

#[test]
fn a_stop_that_failed_says_so_and_stop_is_offered_again() {
    let fake = Fake::new("stop-failed").says("run.hang", "");
    let (window, panel) = asked(&fake);
    let run = start(&window, &panel, "a task").expect("a task that was started");
    window.set_task_state(TaskState::Stopping);
    panel.task_halted(&window, &run.0, Halt::Unread);
    assert_eq!(offered(&window), [Some(false), Some(true)]);
    let said = window.get_task_said();
    assert!(
        said.starts_with("The task was not stopped: an agent"),
        "{said}"
    );
    // Nor does it close a window that was closed to stop the task.
    panel.calls().leaving = true;
    panel.task_halted(&window, &run.0, Halt::LeftRunning);
    assert_eq!(window.get_task_said(), "offhand did not stop the task.");
    assert!(!panel.calls().leaving);
}

#[test]
fn an_ended_task_says_how_it_ended_in_plain_text() {
    // What hides or reorders text, and what would make a second line.
    let fake = Fake::new("ended")
        .says(
            "run.out",
            "done in 2 steps: saved\u{202e}\u{200b} as\u{2028}Stop task\n",
        )
        .says("run.code", "3");
    let (window, panel) = asked(&fake);
    found(&window, AccessibleRole::TextInput, "Task").set_accessible_value("a task");
    let run = Arc::new(Run::start(&fake.offhand(), "", "", "a task").unwrap());
    panel.calls().task = Some(run.clone());
    window.set_task_state(TaskState::Running);
    panel.task_ended(&window, &run, run.end());
    let said = "The task ended, exit code 3. offhand says: done in 2 steps: saved as Stop task";
    assert!(labels(&window, AccessibleRole::Text).contains(&said.into()));
    assert_eq!(offered(&window), [Some(true), Some(false)]);
}

#[test]
fn closing_the_window_stops_its_task_first() {
    let fake = Fake::new("closing").says("run.hang", "");
    let fake = fake.says("agents.out", &fake::list(&[]));
    let (window, panel) = asked(&fake);
    // With no task it closes at once.
    assert!(matches!(panel.closing(), CloseRequestResponse::HideWindow));
    let run = start(&window, &panel, "a task").expect("a task that was started");
    window.window().dispatch_event(WindowEvent::CloseRequested);
    assert!(window.window().is_visible());
    // The task is not in the list, so its program is ended.
    let end = run.0.end();
    assert!(run.0.ended_here());
    panel.task_ended(&window, &run.0, end);
    assert!(!window.window().is_visible());
}
