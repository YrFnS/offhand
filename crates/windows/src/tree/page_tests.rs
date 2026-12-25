//! Tests for `page`, over what UI Automation reported of an Edge 159
//! window that showed a small page: the control type and the framework id
//! of each element, in tree order.

use std::time::Duration;

use offhand_core::config::Web;
use offhand_core::perception::Role;
use offhand_core::platform::{ElementHandle, RawElement};
use windows::Win32::UI::Accessibility::{
    UIA_ButtonControlTypeId, UIA_CONTROLTYPE_ID, UIA_DocumentControlTypeId, UIA_EditControlTypeId,
    UIA_PaneControlTypeId, UIA_WindowControlTypeId,
};

use super::page::{Page, PageReads, behind, without};

/// The control types of the first read, 48 elements: the browser's own
/// frame. The first two are the window and a pane of framework `Win32`,
/// the others are of framework `Chrome`.
const FRAME: [i32; 48] = [
    50032, 50033, 50033, 50033, 50033, 50033, 50000, 50000, 50000, 50033, 50033, 50021, 50000,
    50000, 50026, 50000, 50004, 50033, 50033, 50000, 50033, 50000, 50000, 50000, 50000, 50020,
    50005, 50033, 50033, 50033, 50033, 50033, 50033, 50004, 50018, 50000, 50033, 50018, 50019,
    50000, 50033, 50033, 50033, 50033, 50033, 50000, 50033, 50033,
];
/// Where the second read, a moment later, had the page: before this element.
const PAGE_AT: usize = 33;
/// The page of that second read, all of framework `Chrome`: the document,
/// then a heading, two links with a text between, a button, a text, a
/// field, a text, a check box, and a list, here with 2 of its 30 items.
const PAGE: [i32; 13] = [
    50030, 50020, 50005, 50020, 50005, 50000, 50020, 50004, 50020, 50002, 50008, 50007, 50007,
];

type Element = (UIA_CONTROLTYPE_ID, &'static str);

fn frame() -> Vec<Element> {
    let made_by = |place: usize| if place < 2 { "Win32" } else { "Chrome" };
    let element = |(place, kind): (usize, &i32)| (UIA_CONTROLTYPE_ID(*kind), made_by(place));
    FRAME.iter().enumerate().map(element).collect()
}

/// The frame with `page` where the browser puts a page.
fn with(page: &[Element]) -> Vec<Element> {
    let mut elements = frame();
    elements.splice(PAGE_AT..PAGE_AT, page.iter().copied());
    elements
}

fn missing(elements: &[Element]) -> bool {
    let mut page = Page::default();
    for (control_type, framework) in elements {
        page.see(*control_type, framework);
    }
    page.missing()
}

#[test]
fn the_first_read_of_a_browser_window_misses_its_page() {
    assert!(missing(&frame()));
}

#[test]
fn a_read_that_holds_the_document_misses_nothing() {
    let page = PAGE.map(|kind| (UIA_CONTROLTYPE_ID(kind), "Chrome"));
    assert!(!missing(&with(&page)));
    // A page with nothing on it is a document without children: the read
    // after the first gave 49 elements. Reading again would find no more.
    assert!(!missing(&with(&[(UIA_DocumentControlTypeId, "Chrome")])));
}

#[test]
fn a_window_no_browser_engine_made_is_never_missing_a_page() {
    let win32 = |kind| (kind, "Win32");
    let plain = [
        win32(UIA_WindowControlTypeId),
        win32(UIA_PaneControlTypeId),
        win32(UIA_ButtonControlTypeId),
        win32(UIA_EditControlTypeId),
    ];
    assert!(!missing(&plain));
    // Nor is one whose own text is a document, such as an editor.
    let editor = [
        win32(UIA_WindowControlTypeId),
        win32(UIA_DocumentControlTypeId),
    ];
    assert!(!missing(&editor));
    assert!(!missing(&[
        (UIA_WindowControlTypeId, "WPF"),
        (UIA_ButtonControlTypeId, "")
    ]));
    assert!(!missing(&[]));
}

#[test]
fn only_a_document_of_the_engine_is_its_page() {
    // A browser's frame beside another framework's document, as in an app
    // that hosts a web view next to an editor of its own.
    assert!(missing(&with(&[(UIA_DocumentControlTypeId, "Win32")])));
}

#[test]
fn firefox_is_told_by_its_framework_id_too() {
    let frame = [
        (UIA_WindowControlTypeId, "Gecko"),
        (UIA_ButtonControlTypeId, "Gecko"),
    ];
    assert!(missing(&frame));
    let page = [frame[0], (UIA_DocumentControlTypeId, "Gecko"), frame[1]];
    assert!(!missing(&page));
}

/// As Firefox 162 listed its pages with a second tab in front. With none on
/// screen, all stay.
#[test]
fn a_page_of_a_tab_behind_is_left_out_while_one_shows() {
    let pages = [(Some(1), true), (Some(2), true), (Some(3), false)];
    assert_eq!(behind(&pages), [1, 2]);
    assert!(behind(&pages[..2]).is_empty());
    assert!(behind(&[]).is_empty());

    let page = |id: u64| RawElement {
        identity: Some(id),
        children: vec![RawElement::new(
            ElementHandle(id + 10),
            Role::Button,
            "in it",
        )],
        ..RawElement::new(ElementHandle(id), Role::Document, "page")
    };
    let mut root = RawElement::new(ElementHandle(0), Role::Window, "browser");
    let mut frame = RawElement::new(ElementHandle(9), Role::Group, "");
    frame.children = vec![page(1), page(2), page(3)];
    root.children = vec![frame];
    without(&mut root, &[1, 2]);
    assert_eq!(root.children[0].children, [page(3)]);
}

#[test]
fn the_settings_say_how_often_and_how_far_apart() {
    let web = Web {
        page_reads: 4,
        page_pause_millis: 25,
    };
    let reads = PageReads {
        reads: 4,
        pause: Duration::from_millis(25),
    };
    assert_eq!(PageReads::from(&web), reads);
}
