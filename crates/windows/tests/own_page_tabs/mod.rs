//! Pages the session's window does not show, and documents that are no web
//! page: what `own_page_keys` runs on a second tab, on a list of the page
//! and on the browser's developer tools. Part of `own_page_keys`, whose doc
//! says how these run and what they never do.

use offhand_core::error::ErrorCode;
use offhand_core::perception::{Element, Role};

use super::own_desk::wait_for;
use super::{Desk, FIELD};

/// The first element of `role` whose name starts with `start`, at the last
/// `observe`.
fn starts<'a>(desk: &'a Desk, role: Role, start: &str) -> Option<&'a Element> {
    let named = |element: &&Element| element.role == role && element.name.starts_with(start);
    desk.elements.iter().find(named)
}

/// Observes until the window lists an element of `role` whose name starts
/// with `start`, and gives its number as a line names it.
fn number(desk: &mut Desk, role: Role, start: &str) -> String {
    let found = wait_for(|| {
        desk.observe();
        starts(desk, role, start).map(|element| format!("#{}", element.id))
    });
    found.unwrap_or_else(|| panic!("the window lists a {role:?} named {start:?}"))
}

/// A field of the page named by a `focus` line, and then a link of the
/// page opens another tab in front of it: the keys of the lines that
/// follow would go to the tab in front. Nothing is posted, and both pages
/// show it.
pub fn a_tab_in_the_background_gets_no_key(desk: &mut Desk) {
    desk.observe();
    let (field, keys) = (desk.value(FIELD), desk.line("keys:").to_owned());
    let link = number(desk, Role::Link, "Other tab");
    let lines = format!("focus {{Field}}\nclick {link}\nwait 2000\ntype \"zz\"\nkey enter");
    let stop = desk
        .run(&lines)
        .stopped
        .expect("the lines after the click stopped");
    assert_eq!(stop.line, 4, "the line that types: {}", stop.error);
    assert_eq!(stop.error.code, ErrorCode::Refused, "{}", stop.error);
    let said = &stop.error.message;
    assert!(said.contains("does not show now"), "{said}");
    // The tab in front: its field has the keyboard, and took nothing.
    number(desk, Role::TextField, "Front");
    assert_eq!(desk.value((Role::TextField, "Front")), "");
    assert_eq!(desk.line("front keys:"), "front keys:");
    // Back on the first tab, which took nothing either.
    let tab = number(desk, Role::Tab, "offhand page keys");
    assert_eq!(desk.run(&format!("click {tab}")).stopped, None);
    number(desk, FIELD.0, FIELD.1);
    assert_eq!(desk.value(FIELD), field);
    assert_eq!(desk.line("keys:"), keys);
    // And it takes keys again, with the other tab behind it.
    let wanted = format!("{field}t");
    desk.does("focus {Field}\ntype \"t\"", "back in front", |desk| {
        desk.value(FIELD) == wanted
    });
    println!(
        "RAN: a field of a tab that went to the background was refused ({said:.60}...); the tab \
         in front and the field were given no key"
    );
}

/// A list of the page that only opens: Chromium lists it as a combo box
/// that `set` can write, and a letter chooses the option that starts with
/// it, as `set` would.
pub fn a_letter_chooses_from_a_list_of_the_page(desk: &mut Desk) {
    let list = number(desk, Role::ComboBox, "Choice");
    let listed = starts(desk, Role::ComboBox, "Choice").expect("it was just found");
    let (writable, before) = (listed.capabilities.set_value, listed.value.clone());
    let chose = |desk: &Desk| {
        let now = starts(desk, Role::ComboBox, "Choice");
        now.and_then(|list| list.value.clone()).unwrap_or_default()
    };
    desk.does(&format!("focus {list}\nkey s"), "a letter", |desk| {
        chose(desk).starts_with('s')
    });
    println!(
        "RAN: the page's list read {before:?} and lists `set`: {writable}; `key s` chose {:?}",
        chose(desk)
    );
}

/// The browser's developer tools, docked in the session's window after F12
/// and a click on the browser's own question, are a document too, and their
/// console runs what is typed there as script in the page beside it. Their
/// address is no web address, so nothing is posted for them.
pub fn the_developer_tools_get_no_key(desk: &mut Desk) {
    desk.observe();
    let title = desk.elements[0].name.clone();
    assert_eq!(desk.run("focus {Field}\nkey f12").stopped, None);
    let yes = number(desk, Role::Button, "Open DevTools");
    assert_eq!(desk.run(&format!("click {yes}")).stopped, None);
    let console = number(desk, Role::Tab, "Console");
    assert_eq!(desk.run(&format!("click {console}")).stopped, None);
    for line in ["type \"document.title = 7*6\"", "key enter"] {
        // Found anew each time: the numbers move while the tools load.
        let prompt = number(desk, Role::TextField, "Console prompt");
        let lines = format!("focus {prompt}\n{line}");
        let said = desk.refuses(&lines, ErrorCode::Unsupported);
        assert!(said.contains("starts `devtools:`"), "{said}");
    }
    let now = desk.elements[0].name.clone();
    assert_eq!(now, title, "the console ran what was typed");
    // The page beside the tools still takes its keys.
    let wanted = format!("{}d", desk.value(FIELD));
    desk.does("focus {Field}\ntype \"d\"", "beside the tools", |desk| {
        desk.value(FIELD) == wanted
    });
    println!("RAN: the console of the developer tools was given no text and no key ({title:?})");
}
