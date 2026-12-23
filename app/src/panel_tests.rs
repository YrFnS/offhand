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

/// Agent 2, when nothing but its number and id can be read.
const SILENT: &str = r#"{"number":2,"id":"a20","process":null,"client":null,"desktop":null,"window":null,"state":null,"started":null}"#;

/// The window with no offhand behind it, showing `agents`.
fn window(agents: &str) -> PanelWindow {
    let (window, _) = panel();
    show(&window, agents);
    window
}

/// The same, showing nothing yet. No call to offhand ever hands its answer
/// back, as there is no event loop.
fn panel() -> (PanelWindow, Arc<Panel>) {
    init_no_event_loop();
    let window = PanelWindow::new().unwrap();
    let panel = open(&window, Offhand::new(Some("no-such-offhand".into())));
    window.show().unwrap();
    (window, panel)
}

fn parsed(agents: &str) -> Vec<Agent> {
    let said: Agents = serde_json::from_str(&format!(r#"{{"agents":[{agents}]}}"#)).unwrap();
    said.agents
}

fn show(window: &PanelWindow, agents: &str) {
    update(window, &parsed(agents), |agent| row(agent, 1_000_000));
    window.set_view(View::Agents);
}

fn numbers(window: &PanelWindow) -> Vec<String> {
    let rows = window.get_agents();
    rows.iter().map(|row| row.number.to_string()).collect()
}

/// Where the pointer is when it is on the button `label`.
fn place(window: &PanelWindow, label: &str) -> slint::LogicalPosition {
    let button = button(window, label);
    let (corner, size) = (button.absolute_position(), button.size());
    slint::LogicalPosition::new(corner.x + size.width / 2.0, corner.y + size.height / 2.0)
}

fn click(window: &PanelWindow, position: slint::LogicalPosition) {
    let button = PointerEventButton::Left;
    for event in [
        WindowEvent::PointerMoved { position },
        WindowEvent::PointerPressed { position, button },
        WindowEvent::PointerReleased { position, button },
    ] {
        window.window().dispatch_event(event);
    }
}

fn agent(number: u32, state: &str) -> String {
    format!(
        r#"{{"number":{number},"id":"a{number}0","process":{number}0,"client":"claude-code","desktop":"own","window":{{"app":"charmap","title":"Character Map"}},"state":"{state}","started":992700}}"#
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
    let window = window(SILENT);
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
fn a_new_agent_comes_last_and_moves_no_other() {
    let (window, panel) = panel();
    let both = [agent(2, "ready"), agent(3, "ready")].join(",");
    panel.listed(&window, Ok(parsed(&agent(3, "ready"))));
    let pressed = pressed(&window);
    let pointer = place(&window, "Stop agent 3, claude-code");
    panel.listed(&window, Ok(parsed(&both)));
    assert_eq!(numbers(&window), ["3", "2"]);
    click(&window, pointer);
    assert_eq!(*pressed.borrow(), ["3"]);
    // The order outlives a list that could not be read.
    let failure = Offhand::new(Some("no-such-offhand".into())).agents();
    panel.listed(&window, failure);
    assert_eq!(window.get_view(), View::Failed);
    panel.listed(&window, Ok(parsed(&both)));
    assert_eq!(numbers(&window), ["3", "2"]);
}

#[test]
fn an_agent_keeps_its_line_when_its_entry_cannot_be_read() {
    let window = window(SILENT);
    let pressed = pressed(&window);
    let id = || window.get_agents().row_data(0).unwrap().id;
    // About, Stop all, Stop agent 2.
    for _ in 0..3 {
        press(&window, Key::Tab);
    }
    let known = agent(2, "ready");
    for says in [known.as_str(), SILENT] {
        show(&window, says);
        assert_eq!(id(), "a20");
        press(&window, Key::Return);
    }
    assert_eq!(*pressed.borrow(), ["2", "2"]);
    // Another agent with the number is another line, without the keyboard,
    // also when nothing but its number and id can be read.
    show(&window, &SILENT.replace("a20", "b20"));
    assert_eq!(id(), "b20");
    press(&window, Key::Return);
    assert_eq!(pressed.borrow().len(), 2);
}

#[test]
fn an_agent_stays_stopping_when_its_entry_cannot_be_read() {
    let known = agent(2, "ready");
    // One window for both: the stand-in for a screen is set up once.
    let (window, panel) = panel();
    for (before, after) in [(known.as_str(), SILENT), (SILENT, known.as_str())] {
        panel.calls().stopping.clear();
        panel.listed(&window, Ok(parsed("")));
        panel.listed(&window, Ok(parsed(before)));
        let row = window.get_agents().row_data(0).unwrap();
        panel.stop(row);
        panel.listed(&window, Ok(parsed(after)));
        let row = window.get_agents().row_data(0).unwrap();
        assert_eq!(row.state, AgentState::Stopping, "{after}");
    }
}

#[test]
fn an_agent_without_an_id_has_no_stop_of_its_own() {
    let window = window(&SILENT.replace(r#""a20""#, "null"));
    let stop = button(&window, "Stop agent 2, unknown");
    assert_eq!(stop.accessible_enabled(), Some(false));
}

#[test]
fn an_empty_list_says_only_what_was_looked_at() {
    let window = window("");
    let said = labels(&window, AccessibleRole::Text);
    for wanted in [
        "No agent is in your list.",
        "One that you start in background or drive mode appears here, unless its config file names another agents.folder.",
    ] {
        assert!(said.contains(&wanted.into()), "{said:?}");
    }
}

#[test]
fn no_name_moves_a_stop_or_leaves_its_line() {
    let long = "خريطة الرموز ".repeat(30) + &"W".repeat(300);
    let hostile = format!("a\\nStop agent 9\\u2028\\u202e{long}");
    let said = agent(3, "ready")
        .replace("claude-code", &hostile)
        .replace("Character Map", &hostile)
        .replace("charmap", &long);
    let window = window(&[agent(2, "ready"), said].join(","));
    let rows: Vec<AgentRow> = window.get_agents().iter().collect();
    for text in [&rows[1].client, &rows[1].title] {
        assert!(!text.contains(['\n', '\u{2028}', '\u{202e}']), "{text}");
        assert!(text.chars().count() <= 201);
    }
    let labels = labels(&window, AccessibleRole::Button);
    let buttons: Vec<ElementHandle> = labels[2..]
        .iter()
        .map(|label| button(&window, label))
        .collect();
    let [plain, long] = buttons.as_slice() else {
        panic!("two rows: {labels:?}");
    };
    assert_eq!(plain.absolute_position().x, long.absolute_position().x);
    assert_eq!(plain.size(), long.size());
    assert_eq!(
        long.absolute_position().y,
        plain.absolute_position().y + 40.0
    );
    let width = window
        .window()
        .size()
        .to_logical(window.window().scale_factor())
        .width;
    assert!(long.absolute_position().x + long.size().width <= width);
}

#[test]
fn a_list_read_before_a_stop_ended_is_thrown_away() {
    let (window, panel) = panel();
    panel.stopped(&window, "stopped".into());
    assert!(panel.calls().listing, "the list is read after a stop");
    panel.stopped(&window, "stopped".into());
    panel.listed(&window, Ok(parsed(&agent(2, "ready"))));
    assert!(numbers(&window).is_empty());
    assert!(panel.calls().listing, "and read again");
    panel.listed(&window, Ok(parsed(&agent(2, "stopped"))));
    assert_eq!(numbers(&window), ["2"]);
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
fn a_press_on_stop_reaches_offhand_and_says_what_came_of_it() {
    const STOPPED: &str = r#"{"data":{"stopped":[2]}}"#;
    const FAILED: &str = r#"{"error":{"message":"not stopped: agent 2 (why). The stop key still stops it. Stopped: 1, 3"}}"#;
    // The button, what offhand answers, and how the notice begins.
    let mut steps = vec![
        (
            "Stop agent 2, codex",
            STOPPED,
            "Agent 2 was stopped.",
        ),
        (
            "Stop agent 2, codex",
            "cut",
            "It is not known whether agent 2 was stopped: see its state in the list. offhand gave",
        ),
        (
            "Stop all",
            FAILED,
            "Stop all failed. offhand says: not stopped: agent 2 (why). The stop key still stops it. Stopped: 1, 3",
        ),
        (
            "Stop all",
            "cut",
            "It is not known which agents were stopped: see their states in the list. offhand gave",
        ),
        // No answer is waited for: the window closes at once.
        ("Stop agent 2, codex", STOPPED, ""),
    ]
    .into_iter()
    .peekable();
    init_integration_test_with_system_time();
    let fake = Fake::new("pressed").says("agents.out", &fake::list(&[fake::agent(2, 20)]));
    let window = PanelWindow::new().unwrap();
    let (shown, answers) = (window.as_weak(), fake.answers("stop.out"));
    let (mut looks, mut pressed) = (0, false);
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, Duration::from_millis(20), move || {
        let window = shown.unwrap();
        looks += 1;
        assert!(looks < 3000, "still `{}`", window.get_notice());
        let Some(&(label, answer, notice)) = steps.peek() else {
            return slint::quit_event_loop().unwrap();
        };
        if pressed && window.get_notice().starts_with(notice) {
            steps.next();
            pressed = false;
            return;
        }
        let row = window.get_agents().row_data(0);
        if pressed || row.is_some_and(|row| row.state == AgentState::Ready) {
            if !pressed {
                answers(answer);
            }
            // Pressed at each look, and still one Stop: see the calls.
            button(&window, label).mock_single_click(PointerEventButton::Left);
            pressed = true;
        }
    });
    run_in(&window, fake.offhand()).unwrap();
    let mut stops = fake.calls();
    stops.retain(|call| call != "agents --json");
    let (one, all) = ("stop 2 --id a20 --json", "stop --all --json");
    assert_eq!(stops, [one, one, all, all, one]);
}

#[path = "panel_moves_tests.rs"]
mod moves;
