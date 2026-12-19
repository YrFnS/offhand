//! What the fake platform says of a screen point, asked the way another
//! crate's tests would ask it.

use offhand_core::actions::Button;
use offhand_core::error::ErrorCode;
use offhand_core::perception::{Bounds, Role};
use offhand_core::platform::fake::FakePlatform;
use offhand_core::platform::{
    ElementHandle, InputEvent, Platform, RawElement, Window, WindowHandle,
};

fn window(handle: u64, title: &str) -> Window {
    Window {
        handle: WindowHandle(handle),
        app: "Editor".to_owned(),
        title: title.to_owned(),
        // On a monitor left of the main one.
        bounds: Bounds {
            x: -1280,
            y: 0,
            width: 800,
            height: 600,
        },
        focused: true,
    }
}

fn root(handle: u64, name: &str) -> RawElement {
    RawElement::new(ElementHandle(handle), Role::Window, name)
}

#[test]
fn it_says_which_window_shows_at_a_point_once_a_test_scripts_what_covers() {
    // The window holds the points from -1280,0 to -481,599.
    let mut fake = FakePlatform::new();
    fake.set_window(window(7, "notes.txt"), root(70, "notes.txt"));
    let cannot_say = fake.shows_at(WindowHandle(7), -1000, 100).unwrap_err();
    assert_eq!(cannot_say.code, ErrorCode::Unsupported);

    fake.set_covers(&[Bounds {
        x: -1100,
        y: 0,
        width: 100,
        height: 50,
    }]);
    let mut shows = |x, y| fake.shows_at(WindowHandle(7), x, y).unwrap();
    assert!(shows(-1280, 0) && shows(-481, 599));
    assert!(!shows(-480, 599), "the right edge is outside the window");
    assert!(!shows(-1100, 0) && !shows(-1001, 49), "covered");
    assert!(shows(-1000, 49) && shows(-1001, 50), "beside the cover");
    let gone = fake.shows_at(WindowHandle(9), 0, 0).unwrap_err();
    assert_eq!(gone.code, ErrorCode::StaleRef);
}

#[test]
fn it_names_the_element_of_a_window_at_a_point() {
    let at = |x, y, width, height| {
        Some(Bounds {
            x,
            y,
            width,
            height,
        })
    };
    // A list inside the window, and two buttons inside the list that
    // overlap from -990 to -981.
    let mut save = RawElement::new(ElementHandle(72), Role::Button, "Save");
    save.bounds = at(-1000, 100, 20, 20);
    let mut close = RawElement::new(ElementHandle(73), Role::Button, "Close");
    close.bounds = at(-990, 100, 20, 20);
    let unplaced = RawElement::new(ElementHandle(74), Role::Text, "nowhere");
    let mut list = RawElement::new(ElementHandle(71), Role::List, "Notes");
    list.bounds = at(-1100, 50, 300, 300);
    list.children = vec![save, close, unplaced];
    let mut tree = root(70, "notes.txt");
    tree.bounds = at(-1280, 0, 800, 600);
    tree.children = vec![list];
    let mut fake = FakePlatform::new();
    fake.set_window(window(7, "notes.txt"), tree);

    let mut named = |x, y| {
        let element = fake.element_at(WindowHandle(7), x, y).unwrap();
        element.map(|element| {
            assert!(element.children.is_empty(), "without what is inside it");
            element.name
        })
    };
    // The last in tree order: what is inside comes before what holds it,
    // and of two that overlap the later one.
    assert_eq!(named(-1000, 100).as_deref(), Some("Save"));
    assert_eq!(named(-985, 110).as_deref(), Some("Close"));
    assert_eq!(named(-1100, 50).as_deref(), Some("Notes"));
    assert_eq!(named(-1280, 0).as_deref(), Some("notes.txt"));
    assert_eq!(named(-480, 0), None, "beside the window");

    // What another window covers is not this window's.
    fake.set_covers(&[at(-1000, 100, 5, 5).unwrap()]);
    assert_eq!(fake.element_at(WindowHandle(7), -1000, 100), Ok(None));
    let beside = fake.element_at(WindowHandle(7), -995, 100).unwrap();
    assert_eq!(beside.map(|element| element.name).as_deref(), Some("Save"));
    let gone = fake.element_at(WindowHandle(9), 0, 0).unwrap_err();
    assert_eq!(gone.code, ErrorCode::StaleRef);
}

#[test]
fn it_says_where_the_pointer_is_once_it_has_moved_it() {
    let mut fake = FakePlatform::new();
    let unknown = fake.pointer().unwrap_err();
    assert_eq!(unknown.code, ErrorCode::Unsupported);
    fake.input(&InputEvent::PointerMove { x: -900, y: 40 })
        .unwrap();
    fake.input(&InputEvent::ButtonDown(Button::Left)).unwrap();
    assert_eq!(fake.pointer(), Ok((-900, 40)), "a press moves nothing");
    fake.input(&InputEvent::PointerMove { x: 12, y: 7 })
        .unwrap();
    assert_eq!(fake.pointer(), Ok((12, 7)));
}
