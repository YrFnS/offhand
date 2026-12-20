//! Typing through the group of the keyboard's layout that is active, on a
//! real X server with two layouts, English and Arabic, read back from a
//! GTK field. Ignored by default; `platform_tests` says how to run it. It
//! sets the display's layouts and posts real input, so it runs only where
//! `OFFHAND_REQUIRE_DISPLAY` says the display is a virtual one. It needs
//! what `platform_tests` needs, and `setxkbmap` (Debian: `x11-xkb-utils`,
//! which Xvfb brings).
//!
//! GTK reads each key in the group its press carries, so the field shows
//! what an app gets. The group is locked and latched as a person's key
//! for it does: by a press of a key that gives `ISO_Last_Group`,
//! `ISO_First_Group`, `ISO_Next_Group` or `ISO_Group_Latch`, here a spare
//! key lent that.

use std::process::Command;

use offhand_core::error::ErrorCode;
use offhand_core::perception::Role;
use offhand_core::platform::{InputEvent, PersonWatch, Platform, Window};
use x11rb::protocol::xproto::{ConnectionExt as _, KEY_PRESS_EVENT, KEY_RELEASE_EVENT};

use crate::LinuxPlatform;
use crate::capture_tests::done;
use crate::input::fake;
use crate::keysym::{NO_SYMBOL, lent};
use crate::platform_element_tests::grab_focus;
use crate::platform_read_tests::shown;
use crate::platform_tests::{PATIENCE, platform, start_with, turn, wait_for, window_manager};
use crate::tree_tests::flat;
use crate::typing::{Layout, group};
use crate::typing_live_tests::{kept, skipped, type_each};
use crate::x11::Desktop;

const DEMO: &str = "gtk3-demo";
const ISO_GROUP_LATCH: u32 = 0xfe06;
const ISO_NEXT_GROUP: u32 = 0xfe08;
const ISO_FIRST_GROUP: u32 = 0xfe0c;
const ISO_LAST_GROUP: u32 = 0xfe0e;

/// The layouts of the display's keyboard, set back when the test ends to
/// the one a virtual X server starts with.
pub(crate) struct Layouts;

impl Layouts {
    pub(crate) fn set(layouts: &str) -> Self {
        let set = Command::new("setxkbmap")
            .args(["-layout", layouts])
            .status();
        assert!(set.expect("setxkbmap runs").success(), "{layouts}");
        Self
    }
}

impl Drop for Layouts {
    fn drop(&mut self) {
        _ = Command::new("setxkbmap").args(["-layout", "us"]).status();
    }
}

/// A spare key lent a keysym that changes the group, and pressed once.
/// Dropping it gives the key back. It is the first spare key, which
/// typing lends last: the app may read this press after typing lent its
/// own first key, and would read a press of that key as a character.
struct Switch<'a> {
    own: &'a Desktop,
    spare: u8,
    per: usize,
}

impl<'a> Switch<'a> {
    fn press(own: &'a Desktop, keysym: u32) -> Self {
        let layout = Layout::read(own).expect("the layout");
        let spare = *layout.spares().first().expect("a spare key");
        let switch = Self {
            own,
            spare,
            per: layout.per,
        };
        switch.list(&lent(layout.per, keysym));
        fake(own, KEY_PRESS_EVENT, spare, 0, 0).expect("a press");
        fake(own, KEY_RELEASE_EVENT, spare, 0, 0).expect("a release");
        switch
    }

    fn list(&self, names: &[u32]) {
        let per = u8::try_from(self.per).expect("a short list");
        let conn = self.own.conn();
        done(conn.change_keyboard_mapping(1, self.spare, per, names));
    }
}

impl Drop for Switch<'_> {
    fn drop(&mut self) {
        self.list(&vec![NO_SYMBOL; self.per]);
    }
}

/// The group that is active now, the first as 0.
fn active(own: &Desktop) -> usize {
    let asked = own.conn().query_pointer(own.root).expect("a request");
    group(u16::from(asked.reply().expect("the server answers").mask))
}

/// What the demo's field that shows its text reads.
fn field(platform: &mut LinuxPlatform, window: &Window) -> Option<String> {
    let tree = platform.snapshot(window.handle).ok()?;
    let mut all = flat(&tree).into_iter();
    let shows = all.find(|one| one.role == Role::TextField && !one.state.password);
    shows?.value.clone()
}

/// Holds the field to read `expected`, exactly.
fn reads(platform: &mut LinuxPlatform, window: &Window, expected: &str, when: &str) {
    let read = wait_for(|| field(platform, window).filter(|read| read == expected));
    let last = field(platform, window);
    assert!(
        read.is_some(),
        "{when}: the field reads {last:?}, not {expected:?}"
    );
}

#[test]
#[ignore = "starts a window manager and a GTK demo on the X display and sets its keyboard layouts"]
fn text_is_typed_as_asked_whichever_of_two_layout_groups_is_active_or_latched() {
    if skipped("typing through a second layout group") {
        return;
    }
    let _turn = turn();
    let _kept = kept();
    let mut platform = platform();
    let _window_manager = window_manager(&mut platform);
    let _entries = start_with(DEMO, &["--run=entry_buffer"]);
    let (window, tree) = shown(&mut platform, |window| window.title == "Entry Buffer");
    let plain = flat(&tree)
        .into_iter()
        .find(|one| one.role == Role::TextField && !one.state.password);
    let plain = plain.expect("a field that shows its text");
    grab_focus(&platform, plain.handle);
    let focused = wait_for(|| {
        let found = platform.focused(window.handle).ok().flatten();
        found.filter(|found| found.bounds == plain.bounds)
    });
    focused.expect("the field has the keyboard");

    let own = Desktop::open(PATIENCE).expect("an X server answers at DISPLAY");
    let _layouts = Layouts::set("us,ara");
    let before = Layout::read(&own).expect("the layout");
    // Latin letters, digits, punctuation with Shift and Arabic letters.
    let text = "hello 123 A! مرحبا، ع q?";
    let mut expected = String::new();

    for (lock, second) in [(ISO_LAST_GROUP, 1), (ISO_FIRST_GROUP, 0)] {
        drop(Switch::press(&own, lock));
        assert_eq!(active(&own), second, "the group is locked");
        type_each(&mut platform, text);
        expected.push_str(text);
        let when = format!("group {} of us,ara locked", second + 1);
        reads(&mut platform, &window, &expected, &when);
        println!("RAN: {when}: {text:?} typed into {DEMO} entry_buffer and read back exact");
    }

    // A group latched for the next key alone: the character typed under
    // it, on a spare key, on a key with Shift or on a key of both groups,
    // and the one after it, back in the first group.
    for under in ["q", "!", "1", "ع"] {
        let latch = Switch::press(&own, ISO_GROUP_LATCH);
        assert_eq!(active(&own), 1, "the second group is latched");
        type_each(&mut platform, under);
        assert_eq!(active(&own), 0, "the typed key used the latch up");
        drop(latch);
        type_each(&mut platform, "q");
        expected.push_str(under);
        expected.push('q');
        let when = format!("{under:?} typed with the second group latched, then \"q\"");
        reads(&mut platform, &window, &expected, &when);
        println!("RAN: {when}: read back exact");
    }

    // The keys lent while typing are given back where a batch ends.
    assert_ne!(Layout::read(&own).expect("the layout"), before, "lent");
    _ = platform.person_input(PersonWatch::End);
    assert_eq!(Layout::read(&own).expect("the layout"), before);

    // A third group: an X server does not say what a key gives there, so
    // the character is unsupported and no key is pressed.
    let _three = Layouts::set("us,ara,gr");
    let three = Layout::read(&own).expect("the layout");
    drop(Switch::press(&own, ISO_NEXT_GROUP));
    drop(Switch::press(&own, ISO_NEXT_GROUP));
    assert_eq!(active(&own), 2, "the third group is locked");
    let third = platform.input(&InputEvent::Text("a".to_owned()));
    let third = third.expect_err("no key is known to give it");
    assert_eq!(third.code, ErrorCode::Unsupported, "{third:?}");
    drop(Switch::press(&own, ISO_FIRST_GROUP));
    type_each(&mut platform, "a");
    expected.push('a');
    let when = "\"a\" refused with a third group locked, then typed in the first";
    reads(&mut platform, &window, &expected, when);
    println!("RAN: {when}: {}", third.message);
    drop(platform);
    assert_eq!(Layout::read(&own).expect("the layout"), three);
}
