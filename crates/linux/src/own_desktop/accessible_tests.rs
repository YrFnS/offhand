//! An app of a real toolkit on the agent's own desktop, read and written
//! over the accessibility bus that belongs to that desktop. It needs what
//! `platform_tests` says; the display it runs on stands for the person's, and
//! nothing may show there.

use offhand_core::perception::Role;
use offhand_core::platform::{
    ElementAction, OpenTarget, Platform, Posted, RawElement, WindowHandle,
};

use super::live_app::{Desk, soon};
use crate::LinuxPlatform;
use crate::platform_tests::{turn, wait_for};
use crate::tree_tests::flat;

/// The field that shows its text and takes one, in a window of the demo or a
/// dialog of one.
fn field(platform: &mut LinuxPlatform) -> Option<RawElement> {
    for window in platform.windows().ok()? {
        let mut all = vec![window.handle];
        all.extend(platform.owned(window.handle).ok()?);
        for window in all {
            let Ok(tree) = platform.snapshot(window) else {
                continue;
            };
            let elements = flat(&tree);
            let mut fields = elements.iter().filter(|one| one.role == Role::TextField);
            let shows = |one: &&&RawElement| {
                !one.state.password && one.value.is_some() && one.capabilities.set_value
            };
            if let Some(found) = fields.find(shows) {
                return Some((*found).clone());
            }
        }
    }
    None
}

#[test]
#[ignore = "starts a GTK demo on a virtual X server of its own"]
fn an_app_is_read_and_written_there_and_nothing_shows_on_the_persons_desktop() {
    let _turn = turn();
    let mut desk = Desk::new("own-gtk");
    let entry = "Name=Demo\nExec=gtk3-demo --run=entry_buffer";
    desk.scratch.entry("demo.desktop", entry);
    let demo = OpenTarget::App("Demo".to_owned());
    desk.platform.open(&demo, 3).expect("the demo opens");
    let platform = &mut desk.platform;
    let found = wait_for(|| field(platform)).expect("a field that shows its text");
    let text = "written on a desktop of its own";
    let set = ElementAction::SetValue(text.to_owned());
    platform.act(found.handle, &set).expect("it is written");
    assert!(soon(|| {
        let now = platform.element(found.handle).ok();
        now.is_some_and(|now| now.value.as_deref() == Some(text))
    }));
    // Typed and clicked as a hand does it, by the server of that desktop.
    let window = WindowHandle(platform.kept(found.handle).expect("its window").0);
    assert_eq!(platform.page(window, found.handle), Ok(None), "of no page");
    let typed = Posted::Text {
        to: found.handle,
        text: "0123456789".repeat(4),
    };
    platform.post(window, &typed).expect("it is typed");
    assert!(soon(|| {
        let now = platform.element(found.handle).ok();
        // GTK selects what a field holds when it gets the keyboard, and not
        // where it had it already.
        let value = now.and_then(|now| now.value);
        value.is_some_and(|value| value.starts_with(&"0123456789".repeat(4)))
    }));
    let started = platform.started(Some("demo")).expect("what was started");
    // The display of the test has no window manager, or lists its windows.
    let theirs = LinuxPlatform::new(crate::platform_tests::PATIENCE);
    let theirs = theirs.and_then(|mut person| person.windows());
    let shown = theirs.unwrap_or_default();
    assert!(
        shown.iter().all(|window| window.app != started.app),
        "{shown:?}"
    );
}
