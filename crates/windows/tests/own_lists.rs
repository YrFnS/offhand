//! The lists of options and the fields of a Windows Forms window, on a
//! desktop of offhand's own. Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_lists -- --ignored
//! --test-threads=1 --nocapture`: Windows refuses to start UI Automation on
//! two threads of a process at the same moment.
//!
//! The stand-in is a window that Windows PowerShell makes, in a job that
//! ends with the test. Nothing comes to the person's desktop.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
#[allow(dead_code)]
mod own_forms;

use std::thread::sleep;
use std::time::Duration;

use offhand_core::error::ErrorCode;
use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, Platform, RawElement};
use offhand_windows::WindowsPlatform;
use own_desk::{all, find, wait_for};
use own_forms::{Form, WAIT, options, rest};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_CLOSE};
use windows::core::w;

const NOTE: (Role, &str) = (Role::TextField, "Note");
const FRUITS: [&str; 3] = ["Apples", "Pears", "Plums"];

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn a_field_is_emptied() {
    let mut form = Form::start(false, "lists");
    assert_eq!(form.set(NOTE, ""), Ok(()));
    let note = find(&form.read(), NOTE.0, NOTE.1);
    assert_eq!(note.value.as_deref(), Some(""));
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn a_window_with_an_open_list_is_read_whole_and_its_options_are_chosen() {
    for styles in [false, true] {
        let mut form = Form::start(styles, "lists");
        let closed = form.read();
        assert_eq!(options(&closed), [""; 0]);
        for (list, choice) in [
            ("Fruit", ElementAction::Press),
            ("Tree", ElementAction::Select),
        ] {
            let before = rest(&form.read());
            form.press_button_of(list);
            let open = form.read();
            // Each option and each other element once, and in its list.
            assert_eq!(options(&open), FRUITS, "{list}, styles {styles}");
            assert_eq!(options(&find(&open, Role::ComboBox, list)), FRUITS);
            assert_eq!(rest(&open), before, "{list}, styles {styles}");
            let secret = find(&open, Role::TextField, "Secret");
            assert_eq!((secret.state.password, secret.value), (true, None));

            let news = form.news(|form| {
                assert_eq!(form.act((Role::ListItem, "Pears"), &choice), Ok(()));
            });
            let told = format!(" {list}=Pears");
            assert_eq!(news.matches(&told).count(), 1, "{news:?}, styles {styles}");
            let now = find(&form.read(), Role::ComboBox, list);
            assert_eq!(now.value.as_deref(), Some("Pears"));
            // A press closes the list as a click does, a select leaves it.
            let left: &[&str] = if choice == ElementAction::Press {
                &[]
            } else {
                &FRUITS
            };
            assert_eq!(options(&now), left);
        }
    }
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn no_other_option_is_chosen_when_the_list_changes_as_it_closes() {
    for styles in [false, true] {
        let mut form = Form::start(styles, "lists");
        form.press_button_of("Swap");
        let pressed = form.act((Role::ListItem, "Pears"), &ElementAction::Press);
        assert!(pressed.is_err(), "styles {styles}");
        assert_eq!(form.heard(), " Swap=opened Swap=closed", "styles {styles}");
        assert_eq!(form.shows("Swap"), "", "styles {styles}");
    }
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn no_other_option_is_chosen_when_the_list_changed_since_it_was_read() {
    for styles in [false, true] {
        let mut form = Form::start(styles, "lists");
        form.press_button_of("Fruit");
        let root = form.read();
        let pears = find(&root, Role::ListItem, "Pears").handle;
        // What core does last before it acts: the option is still there.
        let looked = form.platform.element(pears).expect("the option is read");
        assert_eq!(looked.name, "Pears");
        // Only then the app puts its options in another order.
        let turn = ElementAction::SetValue("turn".to_owned());
        let turned = form.act_on(find(&root, NOTE.0, NOTE.1).handle, &turn);
        turned.expect("the field takes a text");
        for choice in [ElementAction::Press, ElementAction::Select] {
            let refused = form.act_on(pears, &choice).expect_err("another is there");
            assert_eq!(refused.code, ErrorCode::StaleRef, "styles {styles}");
        }
        assert_eq!(form.shows("Fruit"), "", "styles {styles}");
        assert_eq!(form.heard(), " Fruit=opened", "styles {styles}");
    }
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn an_option_is_chosen_whatever_its_name_looks_like() {
    for styles in [false, true] {
        let mut form = Form::start(styles, "lists");
        for at in 0..8 {
            form.press_button_of("Odd");
            let list = find(&form.read(), Role::ComboBox, "Odd");
            let is_option = |element: &&&RawElement| element.role == Role::ListItem;
            let (parts, name) = (all(&list), &options(&list)[at]);
            let option = parts.iter().filter(is_option).nth(at);
            let option = option.expect("the list has eight").handle;
            let done = form.act_on(option, &ElementAction::Press);
            assert_eq!(done, Ok(()), "{name:?}, styles {styles}");
            assert_eq!(&form.shows("Odd"), name, "styles {styles}");
        }
    }
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn a_list_that_gets_its_options_as_it_opens_is_opened_for_them() {
    let late = (Role::ComboBox, "Late");
    for styles in [false, true] {
        let mut form = Form::start(styles, "lists");
        // On the person's desktop, in background mode, it stays closed. Such
        // a platform is not told that this thread is on another.
        let mut persons = WindowsPlatform::new(WAIT).expect("it starts");
        persons.windows().expect("it lists the windows here");
        let root = persons.snapshot(form.window).expect("the window is read");
        let pears = ElementAction::SetValue("Pears".to_owned());
        let refused = persons.act(find(&root, late.0, late.1).handle, &pears);
        let refused = refused.expect_err("nothing is chosen").message;
        assert!(refused.contains("drive mode"), "{refused}");
        assert_eq!(form.heard(), "", "styles {styles}");

        // An empty name is none that opening the list could bring.
        let refused = form.set(late, "").expect_err("no option has the name");
        assert!(refused.contains("no option of exactly this name"));
        assert_eq!(form.heard(), "", "styles {styles}");

        for wrong in ["Cherries", "pears"] {
            let news = form.news(|form| {
                let refused = form.set(late, wrong).expect_err("no option has the name");
                assert!(refused.contains("no option of exactly this name"));
            });
            assert_eq!(news, " Late=opened Late=closed", "{wrong}, styles {styles}");
            assert_eq!(form.shows("Late"), "", "{wrong}, styles {styles}");
        }

        let mut form = Form::start(styles, "lists");
        assert_eq!(form.set(late, "Pears"), Ok(()), "styles {styles}");
        let told = " Late=opened Late=closed Late=Pears";
        assert_eq!(form.heard(), told, "styles {styles}");
        assert_eq!(form.shows("Late"), "Pears", "styles {styles}");
        assert_eq!(options(&form.read()), [""; 0], "styles {styles}");
    }
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn an_open_list_is_looked_through_and_left_as_it_is() {
    for styles in [false, true] {
        let mut form = Form::start(styles, "lists");
        form.press_button_of("Fruit");
        let news = form.news(|form| {
            let refused = form.set((Role::ComboBox, "Fruit"), "Cherries");
            let refused = refused.expect_err("no option has the name");
            assert!(refused.contains("no option of exactly this name"));
        });
        assert_eq!(news, "", "styles {styles}");
        assert_eq!(options(&form.read()), FRUITS, "styles {styles}");
    }
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn after_a_refusal_the_old_choice_stands_again() {
    for styles in [false, true] {
        let mut form = Form::start(styles, "lists");
        // The app puts the same options in again, which loses the choice:
        // the second of two that read the same.
        let news = form.news(|form| {
            let refused = form.set((Role::ComboBox, "Refill"), "Cherries");
            let refused = refused.expect_err("no option has the name");
            assert!(refused.contains("nothing was chosen"), "{refused}");
        });
        assert_eq!(news, " Refill=opened Refill=closed", "styles {styles}");
        assert_eq!(form.shows("Refill"), "Pears", "styles {styles}");
        let place = form.news(|form| assert_eq!(form.set(NOTE, "places"), Ok(())));
        assert_eq!(place, " Refill@1", "styles {styles}");

        // It puts in others, and the old choice is not among them.
        let refused = form.set((Role::ComboBox, "Gone"), "Cherries");
        let refused = refused.expect_err("no option has the name");
        assert!(refused.contains("no longer shows"), "{refused}");
        assert_eq!(form.shows("Gone"), "", "styles {styles}");
    }
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn a_choice_the_app_made_as_its_list_opened_is_left() {
    for styles in [false, true] {
        let mut form = Form::start(styles, "lists");
        // First "Pears" is chosen, the second option, and the app chooses
        // the first; then that one is, and it chooses another at its place.
        for chosen in ["Plums", "Apples"] {
            let news = form.news(|form| {
                let refused = form.set((Role::ComboBox, "Bound"), "Cherries");
                let refused = refused.expect_err("no option has the name");
                assert!(refused.contains("no longer shows"), "{refused}");
            });
            let last = format!(" Bound={chosen} Bound=closed");
            assert!(news.ends_with(&last), "{news:?}, styles {styles}");
            assert_eq!(form.shows("Bound"), chosen, "styles {styles}");
        }
    }
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn a_list_that_opens_after_the_wait_is_closed_again() {
    for styles in [false, true] {
        let mut form = Form::start(styles, "busy");
        let late = form.set((Role::ComboBox, "Hang"), "Pears");
        let late = late.expect_err("the app does not answer in time");
        assert!(late.contains("did not answer"), "{late}");
        // Once the app answers again: its list has opened, and closes.
        let closed = wait_for(|| {
            form.platform.snapshot(form.window).ok()?;
            Some(form.heard()).filter(|heard| heard.contains("Hang=closed"))
        });
        let told = " Hang=opened Hang=closed";
        assert_eq!(closed.as_deref(), Some(told), "styles {styles}");
        assert_eq!(options(&form.read()), [""; 0], "styles {styles}");
    }
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn a_box_that_comes_before_the_choice_is_no_done_and_nothing_is_chosen_after_it() {
    // The box is closed before a message to the app times out, and after it.
    for (styles, stays) in [(false, 0), (true, 0), (false, 4), (true, 4)] {
        let mut form = Form::start(styles, "busy");
        let set = form.set((Role::ComboBox, "Box"), "Figs");
        let refused = set.expect_err("nothing was chosen");
        assert!(refused.contains("a box of its app"), "{refused}");
        sleep(Duration::from_secs(stays));
        // SAFETY: the name is a literal, and the message carries nothing.
        // This thread is on the desktop of the stand-in, whose box it is.
        unsafe {
            let shown = FindWindowW(None, w!("a box")).expect("the box is there");
            PostMessageW(Some(shown), WM_CLOSE, WPARAM(0), LPARAM(0)).expect("it is asked");
        }
        // The list opens now, and is closed. No choice comes after it.
        let closed = wait_for(|| {
            form.platform.snapshot(form.window).ok()?;
            Some(form.heard()).filter(|heard| heard.contains("Box=closed"))
        });
        assert!(closed.is_some(), "styles {styles}, {stays} s");
        sleep(Duration::from_secs(1));
        let told = " Box=opened Box=closed";
        assert_eq!(form.heard(), told, "styles {styles}, {stays} s");
        assert_eq!(form.shows("Box"), "Pears", "styles {styles}, {stays} s");
        assert_eq!(options(&form.read()), [""; 0], "styles {styles}, {stays} s");
    }
}
