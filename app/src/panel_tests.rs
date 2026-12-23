use std::cell::RefCell;
use std::rc::Rc;

use i_slint_backend_testing::{
    AccessibleRole, ElementHandle, ElementRoot, init_integration_test_with_system_time,
    init_no_event_loop, testing_backend::mock_elapsed_time,
};
use slint::platform::{Key, PointerEventButton, WindowEvent};

use super::*;
use crate::agents::Agents;
use crate::offhand::tests::{self as fake, Fake};

/// The window with no offhand behind it, showing `agents`.
fn window(agents: &str) -> PanelWindow {
    init_no_event_loop();
    let window = PanelWindow::new().unwrap();
    open(&window, Offhand::new(Some("no-such-offhand".into())));
    show(&window, agents);
    window.show().unwrap();
    window
}

fn show(window: &PanelWindow, agents: &str) {
    let said: Agents = serde_json::from_str(&format!(r#"{{"agents":[{agents}]}}"#)).unwrap();
    let rows = said.agents.iter().map(|agent| row(agent, 1_000_000));
    update(&window.get_agents(), rows.collect());
    window.set_view(View::Agents);
}

fn agent(number: u32, state: &str) -> String {
    format!(
        r#"{{"number":{number},"process":{number}0,"client":"claude-code","desktop":"own","window":{{"app":"charmap","title":"Character Map"}},"state":"{state}","started":992700}}"#
    )
}

fn labels(window: &PanelWindow, role: AccessibleRole) -> Vec<String> {
    let found = window.root_element().query_descendants();
    let found = found.match_accessible_role(role).find_all();
    found
        .iter()
        .map(|element| element.accessible_label().unwrap_or_default().to_string())
        .collect()
}

fn button(window: &PanelWindow, label: &str) -> ElementHandle {
    ElementHandle::find_by_accessible_label(window, label)
        .next()
        .unwrap_or_else(|| panic!("no button `{label}`"))
}

fn press(window: &PanelWindow, key: Key) {
    let text = slint::SharedString::from(char::from(key));
    window
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text });
    mock_elapsed_time(1);
}

/// The numbers of the agents whose Stop was pressed.
fn pressed(window: &PanelWindow) -> Rc<RefCell<Vec<String>>> {
    let numbers = Rc::<RefCell<Vec<String>>>::default();
    let heard = numbers.clone();
    window.on_stop(move |row| heard.borrow_mut().push(row.number.to_string()));
    let heard = numbers.clone();
    window.on_stop_all(move || heard.borrow_mut().push("all".into()));
    numbers
}

#[test]
fn a_screen_reader_hears_each_agent_and_each_button() {
    let person = agent(3, "paused")
        .replace("own", "person")
        .replace(r#"{"app":"charmap","title":"Character Map"}"#, "null")
        .replace("992700", "999990");
    let window = window(&[agent(2, "working"), person].join(","));
    assert_eq!(
        labels(&window, AccessibleRole::ListItem),
        [
            "Agent 2, claude-code, working, charmap – Character Map, on its own hidden desktop, running for 2 h 1 min",
            "Agent 3, claude-code, paused, no window yet, on your desktop, running for less than a minute",
        ]
    );
    assert_eq!(
        labels(&window, AccessibleRole::Button),
        [
            "About",
            "Stop all",
            "Stop agent 2, claude-code",
            "Stop agent 3, claude-code",
        ]
    );
}

#[test]
fn an_agent_that_cannot_be_read_is_shown_and_can_be_stopped() {
    let silent = r#"{"number":2,"process":null,"client":null,"desktop":null,"window":null,"state":null,"started":null}"#;
    let window = window(silent);
    assert_eq!(
        labels(&window, AccessibleRole::ListItem),
        ["Agent 2, unknown, what it says of itself cannot be read"]
    );
    let numbers = pressed(&window);
    button(&window, "Stop agent 2, unknown").invoke_accessible_default_action();
    assert_eq!(*numbers.borrow(), ["2"]);
}

#[test]
fn stop_names_the_agent_of_its_line() {
    let window = window(&[agent(2, "ready"), agent(3, "ready"), agent(4, "stopped")].join(","));
    let pressed = pressed(&window);
    for label in [
        "Stop agent 3, claude-code",
        // Already stopped, so its button is off.
        "Stop agent 4, claude-code",
        "Stop all",
    ] {
        button(&window, label).mock_single_click(PointerEventButton::Left);
    }
    assert_eq!(*pressed.borrow(), ["3", "all"]);
}

#[test]
fn the_keyboard_stays_with_its_agent_when_another_one_ends() {
    let window = window(&[agent(2, "ready"), agent(3, "ready")].join(","));
    let pressed = pressed(&window);
    // Nothing has the focus until the person moves it.
    press(&window, Key::Return);
    press(&window, Key::Escape);
    assert!(pressed.borrow().is_empty());
    // About, Stop all, Stop agent 2, Stop agent 3.
    for _ in 0..4 {
        press(&window, Key::Tab);
    }
    press(&window, Key::Return);
    show(&window, &agent(3, "working"));
    press(&window, Key::Return);
    press(&window, Key::Escape);
    assert_eq!(*pressed.borrow(), ["3", "3"]);
}

#[test]
fn a_click_that_the_list_moves_under_stops_no_other_agent() {
    let window = window(&[agent(2, "ready"), agent(3, "ready"), agent(4, "ready")].join(","));
    let pressed = pressed(&window);
    let stop = button(&window, "Stop agent 3, claude-code");
    let (corner, size) = (stop.absolute_position(), stop.size());
    let position =
        slint::LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0);
    let button = PointerEventButton::Left;
    let mouse = window.window();
    mouse.dispatch_event(WindowEvent::PointerMoved { position });
    mouse.dispatch_event(WindowEvent::PointerPressed { position, button });
    // Agent 2 ends, and agent 4 moves to where the pointer is.
    show(&window, &[agent(3, "ready"), agent(4, "ready")].join(","));
    mock_elapsed_time(50);
    mouse.dispatch_event(WindowEvent::PointerReleased { position, button });
    assert!(!pressed.borrow().contains(&"4".into()), "{pressed:?}");
}

#[test]
fn stop_all_is_open_when_the_list_cannot_be_read() {
    let window = window("");
    assert_eq!(
        button(&window, "Stop all").accessible_enabled(),
        Some(false)
    );
    window.set_view(View::Failed);
    window.set_trouble(crate::ui::Trouble::NoAnswer);
    assert_eq!(button(&window, "Stop all").accessible_enabled(), Some(true));
    window.set_trouble(crate::ui::Trouble::NotFound);
    assert_eq!(
        button(&window, "Stop all").accessible_enabled(),
        Some(false)
    );
}

#[test]
fn escape_closes_about_and_stop_all_stays_in_reach() {
    let window = window(&agent(2, "ready"));
    let pressed = pressed(&window);
    button(&window, "About").mock_single_click(PointerEventButton::Left);
    assert!(labels(&window, AccessibleRole::Image).contains(&"#MadeWithSlint".into()));
    button(&window, "Stop all").mock_single_click(PointerEventButton::Left);
    press(&window, Key::Escape);
    assert_eq!(labels(&window, AccessibleRole::ListItem).len(), 1);
    assert_eq!(*pressed.borrow(), ["all"]);
    // And after the line that had the keyboard is gone.
    for _ in 0..3 {
        press(&window, Key::Tab);
    }
    show(&window, "");
    button(&window, "About").mock_single_click(PointerEventButton::Left);
    press(&window, Key::Escape);
    assert_eq!(
        labels(&window, AccessibleRole::Button),
        ["About", "Stop all"]
    );
}

/// The one test with an event loop: Slint's stand-in has one per process.
#[test]
fn a_press_on_stop_reaches_offhand_and_the_list_is_read_again() {
    init_integration_test_with_system_time();
    let fake = Fake::new("pressed")
        .says("agents.out", &fake::list(&[fake::agent(2, 20)]))
        .says("stop.out", r#"{"data":{"stopped":[2]}}"#);
    let window = PanelWindow::new().unwrap();
    let panel = open(&window, fake.offhand());
    window.show().unwrap();
    panel.refresh();
    let shown = window.as_weak();
    let mut looks = 0;
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, Duration::from_millis(20), move || {
        let window = shown.unwrap();
        looks += 1;
        let done = !window.get_notice().is_empty() && !panel.calls().listing;
        if done || looks > 3000 {
            slint::quit_event_loop().unwrap();
        } else if window.get_agents().row_count() == 1 {
            // Pressed at each look, and still one Stop: the rest find its
            // button off.
            button(&window, "Stop agent 2, codex").mock_single_click(PointerEventButton::Left);
        }
    });
    slint::run_event_loop().unwrap();
    assert_eq!(window.get_notice(), "Agent 2 was stopped.");
    assert_eq!(
        fake.calls(),
        [
            "agents --json",
            "agents --json",
            "stop 2 --json",
            "agents --json"
        ]
    );
}
