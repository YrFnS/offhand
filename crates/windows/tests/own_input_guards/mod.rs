//! What posted input refuses, held on a live Character Map on a desktop of
//! offhand's own, where only a live window can hold it. Part of
//! `own_input`, whose doc says how these tests run and what they never do.

use std::thread::sleep;
use std::time::Duration;

use offhand_core::config::Limits;
use offhand_core::error::ErrorCode;

use super::desk;

/// A letter posted to a button is taken by its window as the access key of
/// another control: before the rule, `type "s"` at "Select" pressed it.
#[test]
#[ignore = "makes a desktop of its own and starts Character Map on it"]
fn a_character_is_refused_at_a_button_and_nothing_changes() {
    let mut desk = desk(Limits::default());
    let typed = desk.run("focus {field}\ntype \"abc\"");
    assert_eq!(typed.stopped, None);
    desk.until("the typed text arrives", |desk| desk.text() == "abc");
    let chosen = desk.chosen().to_owned();

    for line in ["type \"s\"", "key s", "type \"a b\""] {
        let ran = desk.run(&format!("focus {{select}}\n{line}"));
        let stop = ran.stopped.unwrap_or_else(|| panic!("{line} ran"));
        assert_eq!(stop.error.code, ErrorCode::Refused, "{line}");
        assert!(stop.error.message.contains("text field"), "{stop:?}");
        // A press of "Select" adds the chosen character well inside this.
        sleep(Duration::from_millis(300));
        desk.observe();
        assert_eq!(desk.text(), "abc", "{line}");
        assert_eq!(desk.chosen(), chosen, "{line}");
    }
    println!("RAN: a character for a button was refused; the field and the choice stayed");
    desk.end();
}
