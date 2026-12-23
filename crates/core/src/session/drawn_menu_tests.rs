//! A menu that an app draws itself: it takes the keys of the app, and no
//! click.

use super::fixtures::{WINDOW, fake_with};
use super::menu_tests::{MENU, behind, menu, menu_window, run, run_after};
use super::own_input_tests::untouched;
use super::point_fixtures::click;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::Answer;
use crate::platform::fake::FakePlatform;

/// Windows Forms draws the menu of a right click itself, and it takes the
/// keys of its app: Down and Enter sent to a text field chose from it.
#[test]
fn a_menu_the_app_draws_itself_takes_the_keys_but_escape_and_no_click() {
    let with_menu = || {
        let mut fake = fake_with(behind());
        let mut root = menu();
        root.capabilities.focus = true;
        fake.set_drawn_menu(WINDOW, menu_window(), root);
        fake.answer(Answer::Yes);
        fake
    };
    for lines in [
        "focus #7\ntype \"d\"",
        "focus #7\nkey down enter",
        "focus #1\nkey enter escape",
    ] {
        let mut fake = with_menu();
        let (code, said) = run_after(Mode::Background, &mut fake, |_| {}, lines);
        assert_eq!(code, Some(ErrorCode::Refused), "{lines}");
        assert!(said.contains("only `key escape` runs"), "{lines}: {said}");
        assert!(untouched(&fake) && fake.asked().is_empty(), "{lines}");
        // One that opens once the line has passed its checks.
        let mut fake = fake_with(behind());
        let opens = |fake: &mut FakePlatform| {
            fake.set_drawn_menu(WINDOW, menu_window(), menu());
            fake.open_menus_after(1);
        };
        let lines = lines.replace("#7", "#4").replace("#1", "#4");
        let (code, _) = run_after(Mode::Background, &mut fake, opens, &lines);
        assert_eq!(code, Some(ErrorCode::Refused), "{lines}");
        assert!(untouched(&fake), "{lines}");
    }
    // Escape closes it, and what follows is held to the menu again.
    for lines in ["focus #7\nkey escape", "focus #1\nkey escape"] {
        assert_eq!(run(&mut with_menu(), lines), None, "{lines}");
    }
    let mut fake = with_menu();
    let lines = "focus #7\nkey escape enter";
    let (_, said) = run_after(Mode::Background, &mut fake, |_| {}, lines);
    let posted = "the first 1 of the 2 keys were posted";
    assert!(said.starts_with(posted), "{said}");

    // A click goes where it was sent, and is judged by what is there.
    let mut fake = with_menu();
    assert_eq!(run(&mut fake, "click #2\nclick #6"), None);
    assert_eq!(fake.posted()[0], (MENU, click(400, 62)));
    assert_eq!((fake.posted()[1].0, fake.asked().len()), (WINDOW, 1));

    // Drive mode's keys go to it as well.
    for (lines, wanted) in [
        ("type \"d\"", Some(ErrorCode::Refused)),
        ("key enter", Some(ErrorCode::Refused)),
        ("key shift+escape", Some(ErrorCode::Refused)),
        ("key escape", None),
        ("click #2", None),
    ] {
        let mut fake = with_menu();
        let (code, said) = run_after(Mode::Drive, &mut fake, |_| {}, lines);
        assert_eq!(code, wanted, "{lines}: {said}");
        assert_eq!(untouched(&fake), wanted.is_some(), "{lines}");
    }
}
