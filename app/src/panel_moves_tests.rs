//! Lines that move under the pointer, and the line of an agent with more
//! windows than one.

use super::*;

#[test]
fn an_agent_on_both_desktops_is_one_line_with_both_apps() {
    let both = agent(2, "ready").replace("own", "both");
    let other = r#""other_windows":[{"app":"mail","title":"Inbox"}],"state""#;
    let window = window(&both.replace(r#""state""#, other));
    let said = "Agent 2, claude-code, ready, charmap, mail, on your desktop and its own hidden \
                one, running for 2 h 1 min";
    assert_eq!(labels(&window, AccessibleRole::ListItem), [said]);
}

#[test]
fn a_line_names_the_app_of_every_window_and_the_title_of_an_only_one() {
    let others =
        r#""other_windows":[{"app":"mail","title":"Inbox"},{"app":"paint","title":""}],"state""#;
    let window = window(&agent(2, "ready").replace(r#""state""#, others));
    let line = window.get_agents().row_data(0).unwrap();
    assert_eq!((&*line.app, &*line.title), ("charmap, mail, paint", ""));
    show(&window, &agent(2, "ready"));
    let line = window.get_agents().row_data(0).unwrap();
    assert_eq!((&*line.app, &*line.title), ("charmap", "Character Map"));
}

#[test]
fn a_click_that_the_list_moves_under_stops_no_other_agent() {
    let window = window(&[agent(2, "ready"), agent(3, "ready"), agent(4, "ready")].join(","));
    let pressed = pressed(&window);
    let position = place(&window, "Stop agent 3, claude-code");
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
fn a_click_on_lines_that_have_just_moved_does_nothing() {
    let lines = [2, 3, 4, 5].map(|number| agent(number, "ready"));
    let window = window(&lines.join(","));
    let pressed = pressed(&window);
    let pointer = place(&window, "Stop agent 3, claude-code");
    show(&window, &lines[1..].join(","));
    click(&window, pointer);
    // Each line that goes away begins the wait again.
    mock_elapsed_time(500);
    show(&window, &lines[2..].join(","));
    mock_elapsed_time(500);
    click(&window, pointer);
    assert!(pressed.borrow().is_empty(), "{pressed:?}");
    // What names its button needs no wait.
    button(&window, "Stop agent 4, claude-code").invoke_accessible_default_action();
    assert_eq!(*pressed.borrow(), ["4"]);
    mock_elapsed_time(300);
    click(&window, pointer);
    assert_eq!(*pressed.borrow(), ["4", "5"]);
}

#[test]
fn lines_that_a_shorter_notice_moves_take_no_click() {
    let lines: Vec<String> = (2..30).map(|number| agent(number, "ready")).collect();
    let window = window(&lines.join(","));
    let pressed = pressed(&window);
    window.set_notice("a long notice ".repeat(80).into());
    mock_elapsed_time(1000);
    // To the last line, with the list scrolled to its end.
    for _ in 0..30 {
        press(&window, Key::Tab);
    }
    mock_elapsed_time(1000);
    let pointer = place(&window, "Stop agent 29, claude-code");
    window.set_notice("short".into());
    mock_elapsed_time(50);
    let moved = place(&window, "Stop agent 29, claude-code");
    assert!(moved.y > pointer.y);
    click(&window, moved);
    assert!(pressed.borrow().is_empty(), "{pressed:?}");
    mock_elapsed_time(1000);
    click(&window, moved);
    assert_eq!(*pressed.borrow(), ["29"]);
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
