//! What a snapshot prints of a browser's window whose web page was not
//! there yet: the frame alone would read as an empty page.

use offhand_core::config::Limits;
use offhand_core::perception::{Bounds, Filter, Role, Snapshot, View, after};
use offhand_core::platform::fake::FakePlatform;
use offhand_core::platform::{ElementHandle, RawElement, Window, WindowHandle};
use serde_json::Value;

const NOTE: &str = "no web page is listed, only the frame of the browser: the page was not there \
                    yet when the snapshot had used up its reads; observe again after `act` \
                    with `wait 1000`, or raise the settings web.page_reads and web.page_pause_millis\n";

fn shop() -> Window {
    Window {
        handle: WindowHandle(7),
        app: "browser".to_owned(),
        title: "Shop".to_owned(),
        bounds: Bounds {
            x: 0,
            y: 0,
            width: 800,
            height: 600,
        },
        focused: true,
    }
}

/// A browser's window as the platform reads it, with its page or without.
fn browser(page_unread: bool) -> Snapshot {
    let named = |id, role, name: &str| RawElement::new(ElementHandle(id), role, name);
    let mut root = named(1, Role::Window, "Shop");
    root.children = vec![named(2, Role::Button, "Reload")];
    if !page_unread {
        root.children.push(named(3, Role::Document, "Shop"));
    }
    root.state.page_unread = page_unread;
    let mut fake = FakePlatform::new();
    fake.set_window(shop(), root);
    Snapshot::read(&mut fake, WindowHandle(7)).expect("the window is scripted")
}

fn view<'a>(snapshot: &'a Snapshot, filter: &Filter) -> View<'a> {
    let view = snapshot.view(filter, &Limits::default());
    view.expect("the filter names no id")
}

#[test]
fn a_window_without_its_page_says_so_and_what_to_do() {
    let snapshot = browser(true);
    let all = view(&snapshot, &Filter::default());
    let frame = "#1 window \"Shop\"\n #2 button \"Reload\"\n";
    assert_eq!(all.to_text(), format!("{frame}{NOTE}"));
    let json = all.to_json();
    assert_eq!(json["page_unread"], true);
    assert_eq!(json["elements"][0]["state"]["page_unread"], true);
    assert_eq!(json["elements"][1]["state"].get("page_unread"), None);

    // A search that finds nothing is where it matters most.
    let search = Filter {
        text: Some("Basket".to_owned()),
        ..Filter::default()
    };
    let none = view(&snapshot, &search);
    assert_eq!((none.total(), none.to_text()), (0, NOTE.to_owned()));
    assert_eq!(none.to_json()["page_unread"], true);
}

#[test]
fn it_is_said_after_the_lines_of_a_batch_too_when_only_what_is_new_is_listed() {
    let (before, now) = (browser(false), browser(true));
    let (before, now) = (
        view(&before, &Filter::default()),
        view(&now, &Filter::default()),
    );
    let text = after(&now, Some((1, &before)), 0);
    assert!(text.ends_with(NOTE), "{text}");
}

#[test]
fn a_window_with_its_page_says_nothing_of_it() {
    let snapshot = browser(false);
    let all = view(&snapshot, &Filter::default());
    let text = "#1 window \"Shop\"\n #2 button \"Reload\"\n #3 document \"Shop\"\n";
    assert_eq!(all.to_text(), text);
    let json = all.to_json();
    assert_eq!(json.get("page_unread"), None::<&Value>);
    assert_eq!(json["elements"][0]["state"].get("page_unread"), None);
}

/// Another wait brings nothing there, so it says what does.
#[test]
fn a_browser_that_keeps_its_page_to_itself_says_how_to_start_it() {
    let mut fake = FakePlatform::new();
    let mut root = RawElement::new(ElementHandle(1), Role::Window, "Shop");
    root.state.page_withheld = true;
    fake.set_window(shop(), root);
    let snapshot = Snapshot::read(&mut fake, WindowHandle(7)).expect("the window is scripted");
    let all = view(&snapshot, &Filter::default());
    let text = all.to_text();
    let frame = "#1 window \"Shop\"\nno web page is listed, only the frame of the browser: ";
    assert!(text.starts_with(frame), "{text}");
    assert!(text.contains("--force-renderer-accessibility"), "{text}");
    let json = all.to_json();
    assert_eq!(json["page_withheld"], true);
    assert_eq!(json["elements"][0]["state"]["page_withheld"], true);
    assert_eq!(json.get("page_unread"), None);
}
