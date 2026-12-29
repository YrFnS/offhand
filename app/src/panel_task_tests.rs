//! The task the window starts: what Start gives offhand, and what the window
//! offers and says while the task runs and once it has ended.

use slint::CloseRequestResponse;

use super::*;
use crate::run::tests::{Over, process, runs};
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

/// Types a task and takes the keyboard to Start, which comes after the App
/// field. Start is not pressed.
fn at_start(window: &PanelWindow) {
    found(window, AccessibleRole::TextInput, "Task").set_accessible_value("a task");
    found(window, AccessibleRole::TextInput, "App").mock_single_click(PointerEventButton::Left);
    press(window, Key::Tab);
}

/// The task that was started ends, and the window hears of it.
fn ends(window: &PanelWindow, panel: &Arc<Panel>) {
    let run = panel.calls().task.clone();
    let run = run.expect("a task that was started");
    panel.task_ended(window, &run, run.end());
}

#[test]
fn enter_held_on_start_starts_the_task_once() {
    let fake = Fake::new("held");
    let (window, panel) = asked(&fake);
    at_start(&window);
    let enter = slint::SharedString::from(char::from(Key::Return));
    let pressed = WindowEvent::KeyPressed {
        text: enter.clone(),
    };
    window.window().dispatch_event(pressed);
    // It ends at once, as one that offhand refuses does, with Enter down.
    ends(&window, &panel);
    assert_eq!(offered(&window), [Some(true), Some(false)]);
    for _ in 0..3 {
        let held = WindowEvent::KeyPressRepeated {
            text: enter.clone(),
        };
        window.window().dispatch_event(held);
        assert!(panel.calls().task.is_none());
    }
    window
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: enter });
    // Nor does the next key start it, until the person is on Start again.
    press(&window, Key::Return);
    press(&window, Key::Space);
    assert!(panel.calls().task.is_none());
    at_start(&window);
    press(&window, Key::Return);
    ends(&window, &panel);
}

#[test]
fn start_without_a_task_starts_nothing() {
    let fake = Fake::new("no-task");
    let (window, panel) = asked(&fake);
    assert_eq!(offered(&window), [Some(false), Some(false)]);
    // Spaces are no task: Start is not offered, and does nothing.
    assert!(start(&window, &panel, "  ").is_none());
    assert_eq!(offered(&window), [Some(false), Some(false)]);
    window.invoke_start_task("  ".into(), "".into(), "".into());
    assert!(panel.calls().task.is_none() && fake.calls().is_empty());
    assert_eq!(window.get_task_state(), TaskState::Idle);
    found(&window, AccessibleRole::TextInput, "Task").set_accessible_value(" a ");
    assert_eq!(offered(&window), [Some(true), Some(false)]);
}

/// Where each control of the task is, and how large.
fn places(window: &PanelWindow) -> Vec<(String, f32, f32, f32, f32)> {
    let all = window.root_element().query_descendants().find_all();
    let roles = [
        AccessibleRole::TextInput,
        AccessibleRole::RadioButton,
        AccessibleRole::Button,
    ];
    let controls = all.iter().filter(|control| {
        let role = control.accessible_role();
        role.is_some_and(|role| roles.contains(&role))
    });
    controls
        .map(|control| {
            let (corner, size) = (control.absolute_position(), control.size());
            let label = control.accessible_label().unwrap_or_default().to_string();
            (label, corner.x, corner.y, size.width, size.height)
        })
        .filter(|(label, ..)| label != "About" && label != "Stop all")
        .collect()
}

#[test]
fn no_control_of_the_task_moves_with_what_the_window_says() {
    let fake = Fake::new("places");
    let (window, _panel) = asked(&fake);
    let places_before = places(&window);
    let labels: Vec<&str> = places_before.iter().map(|place| &*place.0).collect();
    // In the order Tab goes: the choices come before Start.
    let modes = ["dry-run", "background", "auto", "drive"];
    let mut order = vec!["Task", "as the config file says"];
    order.extend(modes);
    order.extend(["App", "Start task", "Stop task"]);
    assert_eq!(labels, order);
    // The longest it says of a task, of a Stop above, and both.
    window.set_task_said("a long end of a task ".repeat(40).into());
    assert_eq!(places(&window), places_before);
    window.set_notice("a long notice ".repeat(80).into());
    mock_elapsed_time(1000);
    assert_eq!(places(&window), places_before);
    window.set_task_said("".into());
    assert_eq!(places(&window), places_before);
}

#[test]
fn tab_goes_from_the_task_by_the_mode_and_the_app_to_start() {
    let fake = Fake::new("tab");
    let (window, panel) = asked(&fake);
    let field = found(&window, AccessibleRole::TextInput, "Task");
    field.set_accessible_value("a task");
    field.mock_single_click(PointerEventButton::Left);
    let app = found(&window, AccessibleRole::TextInput, "App");
    // At each stop a letter, which only a field takes, and Enter, which only
    // a button takes.
    let (mut in_app, mut on_start) = (None, None);
    for stop in 1..10 {
        press(&window, Key::Tab);
        let text = slint::SharedString::from("z");
        let pressed = WindowEvent::KeyPressed { text: text.clone() };
        window.window().dispatch_event(pressed);
        window
            .window()
            .dispatch_event(WindowEvent::KeyReleased { text });
        press(&window, Key::Return);
        if in_app.is_none() && app.accessible_value().as_deref() == Some("z") {
            in_app = Some(stop);
        }
        if panel.calls().task.is_some() {
            on_start = Some(stop);
            break;
        }
    }
    let _run = panel.calls().task.clone().map(Over);
    // The mode is between the task and the app, and Start comes last.
    assert!(
        in_app > Some(1) && on_start > in_app,
        "{in_app:?} {on_start:?}"
    );
    assert_eq!(field.accessible_value().as_deref(), Some("a task"));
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
fn a_task_that_left_the_list_is_not_called_ended_while_its_program_runs() {
    let fake = Fake::new("gone").says("run.hang", "");
    let (window, panel) = asked(&fake);
    let run = start(&window, &panel, "a task").expect("a task that was started");
    // In the list at the first look, and gone from it at the next one,
    // which `offhand stop` is not called after.
    let listed = fake::list(&[fake::agent(2, process(&run))]);
    let fake = fake.says("agents.out", &listed);
    let fake = fake.says("agents.then", &fake::list(&[]));
    window.set_task_state(TaskState::Stopping);
    let halt = run.0.halt(&fake.offhand());
    assert_eq!(halt, Halt::Gone);
    let mut calls = fake.calls();
    calls.retain(|call| call != "run a task");
    assert_eq!(calls, ["agents --json", "agents --json"]);
    assert!(runs(&run) && !run.0.ended_here());
    panel.task_halted(&window, &run.0, halt);
    assert_eq!(offered(&window), [Some(false), Some(true)]);
    let said = window.get_task_said();
    assert!(said.contains("the program this window started still runs"));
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
    // One that left offhand's list has not ended while its program runs.
    panel.task_halted(&window, &run.0, Halt::Gone);
    assert_eq!(offered(&window), [Some(false), Some(true)]);
    let said = window.get_task_said();
    assert!(said.contains("the program this window started still runs"));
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

#[path = "panel_tray_tests.rs"]
mod tray;
