//! What `act` refuses before it sends anything: a menu that takes the
//! mouse and keyboard, a radio button to toggle, a text D-Bus cannot carry.

use offhand_core::error::ErrorCode;
use offhand_core::platform::ElementAction;

use crate::act_tests::{acting, did, run, things};

#[test]
fn a_text_with_a_nul_is_refused_before_anything_is_sent() {
    let (fake, done) = acting("nul", things(), Some(true));
    let text = ElementAction::SetValue("a\0b".to_owned());
    for path in ["/entry", "/secret", "/slider"] {
        let failed = run(&fake, path, &text).expect_err("D-Bus carries no NUL in a string");
        assert_eq!(failed.code, ErrorCode::Unsupported, "{path}: {failed:?}");
        assert!(failed.message.contains("NUL"), "{path}: {}", failed.message);
    }
    assert_eq!(did(&done), Vec::<String>::new());
}

#[test]
fn what_opens_a_menu_is_not_pressed_and_a_radio_button_is_not_toggled() {
    let (fake, done) = acting("menus", things(), Some(true));
    // A combo box, a menu bar's item (role menu) and a button with a menu
    // below it open a menu with a grab of the mouse and the keyboard.
    for path in ["/combo", "/file", "/menubtn"] {
        for action in [
            ElementAction::Press,
            ElementAction::Toggle,
            ElementAction::Select,
        ] {
            let failed = run(&fake, path, &action).expect_err("it opens a menu");
            assert_eq!(failed.code, ErrorCode::Unsupported, "{path} {action:?}");
            let says = &failed.message;
            assert!(says.contains("opens a menu"), "{path}: {says}");
            assert!(says.contains("drive mode clicks it"), "{path}: {says}");
        }
    }
    // A radio button is pressed by a click, and a toggle flips nothing.
    let failed = run(&fake, "/radio", &ElementAction::Toggle).expect_err("a radio");
    assert_eq!(failed.code, ErrorCode::Unsupported);
    run(&fake, "/radio", &ElementAction::Press).expect("a radio is pressed");
    // A plain toggle button next to them still is.
    run(&fake, "/box", &ElementAction::Press).expect("a box is pressed");
    assert_eq!(did(&done), ["DoAction /radio 0", "DoAction /box 0"]);
}
