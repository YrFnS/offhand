//! The marks of offhands on a real X server: when a mark is written, a key
//! that a killed offhand left down, two offhands that lend at once, and
//! a mark that no offhand wrote. Ignored by default; `platform_tests` says
//! how to run them. They post real input, so they run only where
//! `OFFHAND_REQUIRE_DISPLAY` says the display is a virtual one. They need
//! the X server alone, and `kill` and `true`.

use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

use offhand_core::platform::{PersonWatch, Platform};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    AtomEnum, ChangeWindowAttributesAux, ConnectionExt as _, EventMask, KEY_PRESS_EVENT,
    KEY_RELEASE_EVENT, KeyButMask, Mapping, PropMode, Property,
};
use x11rb::wrapper::ConnectionExt as _;

use crate::capture_tests::done;
use crate::input::fake;
use crate::keysym::{SHIFT_L, character, is_lent};
use crate::lend::Lends;
use crate::lend_live_tests::{kill, waiting};
use crate::mark;
use crate::platform_tests::{PATIENCE, platform, turn, wait_for};
use crate::typing::Layout;
use crate::typing_live_tests::{kept, settled, skipped, type_each, typed_into};
use crate::x11::Desktop;

const LAMBDA: u32 = 0x0100_03bb;
const AIN: u32 = 0x0100_0639;
const BACKSPACE: u32 = 0xff08;
const KP_DECIMAL: u32 = 0xffae;
const CONTROL_L: u32 = 0xffe3;

/// The numbers of the mark of the process `process`. None where it has
/// no mark.
pub(crate) fn mark_of(own: &Desktop, process: u32) -> Option<Vec<u32>> {
    let atom = mark::atom(own, process).expect("the server names the mark");
    let read = own.property(own.root, atom, 64);
    let read = read.expect("the server answers").expect("the root window");
    read.value32().map(Iterator::collect)
}

/// Whether the key `code` is down.
fn down(own: &Desktop, code: u8) -> bool {
    let asked = own.conn().query_keymap().expect("a request");
    let keys = asked.reply().expect("the server answers").keys;
    keys[usize::from(code / 8)] & (1 << (code % 8)) != 0
}

/// What `own` was sent since the last call, a letter for each: `p` a
/// mark of this process written and `d` taken away, `m` the layout
/// changed, `P` a key press and `R` a key release.
fn sent(own: &Desktop) -> String {
    let mark = mark::atom(own, std::process::id()).expect("the server names the mark");
    let asked = own.conn().get_input_focus().expect("a request");
    asked.reply().expect("the server answers");
    let mut sent = String::new();
    while let Some(event) = own.conn().poll_for_event().expect("the connection holds") {
        if let Event::PropertyNotify(change) = &event
            && change.atom == mark
        {
            let taken = change.state == Property::DELETE;
            sent.push(if taken { 'd' } else { 'p' });
        } else if let Event::MappingNotify(change) = &event
            && change.request == Mapping::KEYBOARD
        {
            sent.push('m');
        } else if matches!(event, Event::KeyPress(_)) {
            sent.push('P');
        } else if matches!(event, Event::KeyRelease(_)) {
            sent.push('R');
        }
    }
    sent
}

#[test]
#[ignore = "needs a virtual X server; see platform_tests"]
fn a_key_is_in_the_mark_before_it_changes_or_goes_down_and_out_of_it_after() {
    if skipped("the order of a mark and its keys") {
        return;
    }
    let _turn = turn();
    let _kept = kept();
    let mut platform = platform();
    let own = Desktop::open(PATIENCE).expect("an X server answers at DISPLAY");
    let window = typed_into(&own);
    let keys = EventMask::KEY_PRESS | EventMask::KEY_RELEASE;
    let keys = ChangeWindowAttributesAux::new().event_mask(keys);
    done(own.conn().change_window_attributes(window, &keys));
    let marks = ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE);
    done(own.conn().change_window_attributes(own.root, &marks));
    let before = Layout::read(&own).expect("the layout");
    let me = std::process::id();
    // The server says the layout changed where its keyboard is first
    // pressed through XTEST, and that is not these tests' matter.
    type_each(&mut platform, "a");
    _ = sent(&own);

    // A key of the layout: in the mark while it is down, and no longer.
    type_each(&mut platform, "a");
    assert_eq!(sent(&own), "pPRd");
    assert_eq!(mark_of(&own, me), None);

    // A lent key: marked, then changed, then marked as down, pressed and
    // let go, and then marked as lent alone.
    type_each(&mut platform, "λ");
    assert_eq!(sent(&own), "pmpPRp");
    let spare = *before.spares().last().expect("a spare key");
    assert_eq!(mark_of(&own, me), Some(vec![0, 0, spare.into(), LAMBDA]));

    // Shift is in the mark before it goes down, and the key after it.
    type_each(&mut platform, "A");
    assert_eq!(sent(&own), "pPpPRpRp");

    // Given back: the key is emptied, and then the mark is taken away.
    _ = platform.person_input(PersonWatch::End);
    assert_eq!(sent(&own), "md");
    assert_eq!(mark_of(&own, me), None);
    assert_eq!(Layout::read(&own).expect("the layout"), before);
    drop(platform);
    done(own.conn().destroy_window(window));
    println!("RAN: each key was in the mark before it changed or went down");
}

#[test]
#[ignore = "needs a virtual X server; see platform_tests"]
fn a_typed_key_a_killed_offhand_left_down_is_let_go_and_repeats_no_more() {
    if skipped("letting go of a key a killed offhand left down") {
        return;
    }
    let _turn = turn();
    let _kept = kept();
    let own = Desktop::open(PATIENCE).expect("an X server answers at DISPLAY");
    let window = typed_into(&own);
    let presses = ChangeWindowAttributesAux::new().event_mask(EventMask::KEY_PRESS);
    done(own.conn().change_window_attributes(window, &presses));
    let layout = Layout::read(&own).expect("the layout");
    let key = layout.key_for(0x61, 0).expect("a key gives a").0;
    let pressed = || sent(&own).matches('P').count();

    let mut child = waiting("key");
    let id = child.0.id();
    let marked = || mark_of(&own, id) == Some(vec![0, key.into()]);
    let left = wait_for(|| (down(&own, key) && marked()).then_some(()));
    left.expect("the child presses the key and says so in its mark");
    kill(&mut child, "-KILL");
    assert!(down(&own, key) && marked(), "the key stays down");
    // A key that is down repeats: presses arrive that no one makes.
    _ = pressed();
    let repeats = wait_for(|| Some(pressed()).filter(|presses| *presses > 0));
    repeats.expect("the key that was left down repeats");

    // The next batch of any offhand lets go of it.
    let mut next = platform();
    let began = next.person_input(PersonWatch::Start { moves: false });
    began.expect("the batch starts").expect("a watch runs");
    assert!(!down(&own, key), "the key is let go");
    assert_eq!(mark_of(&own, id), None, "the mark is gone");
    _ = pressed();
    // Longer than a key is down before it repeats.
    sleep(Duration::from_secs(1));
    assert_eq!(pressed(), 0, "no press arrives after");
    _ = next.person_input(PersonWatch::End);
    drop(next);
    settled();
    done(own.conn().destroy_window(window));
    println!("RAN: a key left down by KILL repeated, was let go at the next batch and was quiet");
}

#[test]
#[ignore = "needs a virtual X server; see platform_tests"]
fn the_marks_of_two_offhands_both_stay_and_only_a_killed_ones_key_is_emptied() {
    if skipped("two offhands that lend at once") {
        return;
    }
    let _turn = turn();
    let _kept = kept();
    let own = Desktop::open(PATIENCE).expect("an X server answers at DISPLAY");
    let before = Layout::read(&own).expect("the layout");
    let last = *before.spares().last().expect("a spare key");
    let shift = before.key_for(SHIFT_L, 0).expect("a Shift key").0;
    let held = || {
        let asked = own.conn().query_pointer(own.root).expect("a request");
        let mask = asked.reply().expect("the server answers").mask;
        mask.contains(KeyButMask::SHIFT)
    };

    // The first offhand lends the last spare key and holds Shift.
    let mut first = waiting("shift");
    let id = first.0.id();
    let its = Some(vec![shift.into(), 0, last.into(), AIN]);
    let marked = wait_for(|| (mark_of(&own, id) == its && held()).then_some(()));
    marked.expect("the first offhand marks what it lends and holds");

    // The second, this process, lends another key while the first lives.
    let mut second = Lends::default();
    let layout = Layout::read(&own).expect("the layout");
    let lent = second.lend(&own, &layout.spares(), layout.per, LAMBDA);
    let code = lent.expect("a second key is lent");
    assert_ne!(code, last);
    let mine = Some(vec![0, 0, code.into(), LAMBDA]);
    let me = std::process::id();
    assert_eq!(mark_of(&own, me), mine);
    assert_eq!(mark_of(&own, id), its, "the first mark is not written over");
    // A look while both live undoes nothing.
    second.recover(&own, true).expect("a look");
    assert_eq!((mark_of(&own, id), held()), (its, true));

    kill(&mut first, "-KILL");
    second
        .recover(&own, true)
        .expect("what the first left is undone");
    assert_eq!(mark_of(&own, id), None, "the first mark is gone");
    assert!(!held(), "its Shift is let go");
    let now = Layout::read(&own).expect("the layout");
    assert_eq!(now.of(last), before.of(last), "its key is emptied");
    let kept = now.of(code).is_some_and(|names| is_lent(names, LAMBDA));
    assert!(kept, "the second's key is untouched");
    assert_eq!(mark_of(&own, me), mine, "and so is its mark");

    second.give_back(&own, true).expect("given back");
    assert_eq!(Layout::read(&own).expect("the layout"), before);
    assert_eq!(mark_of(&own, me), None);
    println!("RAN: two offhands lent at once; the killed one's key alone was emptied");
}

#[test]
#[ignore = "needs a virtual X server; see platform_tests"]
fn a_mark_no_offhand_wrote_has_no_key_emptied_and_no_modifier_let_go() {
    if skipped("a forged mark") {
        return;
    }
    let _turn = turn();
    let _kept = kept();
    let own = Desktop::open(PATIENCE).expect("an X server answers at DISPLAY");
    let window = typed_into(&own);
    let before = Layout::read(&own).expect("the layout");
    let key = |keysym: u32| before.key_for(keysym, 0).expect("the layout has the key").0;
    let (backspace, decimal) = (key(BACKSPACE), key(KP_DECIMAL));
    let (a, control) = (key(0x61), key(CONTROL_L));
    // No key of this layout reads as a key that was lent a character.
    let reads_lent = |code: u8| {
        let names = before.of(code).unwrap_or_default();
        names
            .first()
            .is_some_and(|name| character(*name).is_some() && is_lent(names, *name))
    };
    let alike: Vec<u8> = (before.first..=u8::MAX)
        .filter(|code| reads_lent(*code))
        .collect();
    assert!(alike.is_empty(), "{alike:?}");

    // A process that is gone, and a mark in its name.
    let mut gone = Command::new("true").spawn().expect("true starts");
    let id = gone.id();
    gone.wait().expect("true ends");
    let atom = mark::atom(&own, id).expect("the server names the mark");
    let forge = |values: &[u32]| {
        let (mode, kind) = (PropMode::REPLACE, AtomEnum::CARDINAL);
        done(
            own.conn()
                .change_property32(mode, own.root, atom, kind, values),
        );
        assert_eq!(mark_of(&own, id).as_deref(), Some(values));
    };
    let mut lends = Lends::default();

    // Keys named as lent: with what they list, with a character they do
    // not list, and codes that are no key.
    let (back, point, letter) = (backspace.into(), decimal.into(), a.into());
    forge(&[
        0, 0, back, BACKSPACE, point, KP_DECIMAL, back, 0x61, letter, 0x61, 300, 0x61,
    ]);
    lends.recover(&own, true).expect("a look");
    assert_eq!(Layout::read(&own).expect("the layout"), before);
    assert_eq!(
        mark_of(&own, id),
        None,
        "a dead process's mark is taken away"
    );

    // Keys named as held down: Ctrl, which another program holds, is not
    // let go, and a number that is no key is passed over.
    fake(&own, KEY_PRESS_EVENT, control, 0, 0).expect("another program holds Ctrl");
    forge(&[control.into(), control.into()]);
    lends.recover(&own, true).expect("a look");
    forge(&[3, 300]);
    lends.recover(&own, true).expect("a look");
    let still = down(&own, control);
    fake(&own, KEY_RELEASE_EVENT, control, 0, 0).expect("lets go");
    assert!(still, "Ctrl stays down");

    // A mark with nothing to undo is the last thing a look sends, and it
    // is gone though that connection asks nothing after.
    let other = Desktop::open(PATIENCE).expect("an X server answers at DISPLAY");
    forge(&[3, 300]);
    Lends::default().recover(&other, true).expect("a look");
    let taken = wait_for(|| mark_of(&own, id).is_none().then_some(()));
    taken.expect("the mark is taken away with no request after it");

    // What remains: a key a `type` line presses is let go, as any
    // program on the display can let go of a key.
    fake(&own, KEY_PRESS_EVENT, a, 0, 0).expect("another program holds a");
    forge(&[0, letter]);
    lends.recover(&own, true).expect("a look");
    let still = down(&own, a);
    fake(&own, KEY_RELEASE_EVENT, a, 0, 0).expect("lets go");
    assert!(!still, "the key of a character is let go");
    assert_eq!(Layout::read(&own).expect("the layout"), before);
    done(own.conn().destroy_window(window));
    println!("RAN: a forged mark emptied no key and let go of no modifier");
}
