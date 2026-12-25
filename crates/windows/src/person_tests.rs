//! What the watch for the person's input makes of one event, and what it
//! forgets. The hooks themselves need a desktop: `tests/person.rs`.

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::config::Drive;
use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT_KEYBOARD, INPUT_MOUSE};
use windows::Win32::UI::WindowsAndMessaging::{
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_XBUTTONDOWN, WM_XBUTTONUP,
};

use crate::input::{keyboard, mouse};
use crate::person::{
    InputWatch, Kind, MARK, Verdict, judge, mouse_kind, note, pressing, see_within,
};
use crate::person_thread_tests::alone;

const KINDS: [Kind; 3] = [Kind::Act, Kind::Release, Kind::Move];

#[test]
fn an_injected_event_with_the_mark_is_offhands_own_whatever_its_kind() {
    for kind in KINDS {
        for moves in [false, true] {
            assert_eq!(judge(true, MARK, kind, moves), Verdict::Own, "{kind:?}");
        }
    }
}

/// UI Automation performs the press of a list item by a click of its own
/// (`classic`), which must not pass for the person's.
#[test]
fn an_injected_click_during_a_press_does_not_count_and_the_persons_own_does() {
    let _alone = alone();
    let click = |injected| judge(injected, 0, Kind::Act, true);
    assert_eq!(pressing(true, || click(true)), Verdict::Ignored);
    assert_eq!(pressing(true, || click(false)), Verdict::Person);
    let own = pressing(true, || judge(true, MARK, Kind::Act, true));
    assert_eq!(own, Verdict::Own);
    assert_eq!(click(true), Verdict::Person, "the press is over");
    let elsewhere = pressing(false, || click(true));
    assert_eq!(
        elsewhere,
        Verdict::Person,
        "a press on the agent's own desktop"
    );
}

/// Windows shows the hooks nothing while a window of an elevated program is in
/// front, and drops the input: the watch says that it would miss the person's.
#[test]
fn a_watch_that_missed_what_offhand_posted_says_that_it_is_blind() {
    let _alone = alone();
    let mut watch = InputWatch::begin(true, || Ok(())).expect("a watch with no hooks starts");
    let seen = watch.posting(|| {
        note(Verdict::Own);
        Ok(())
    });
    assert!(seen.is_ok() && !watch.seen().blind);
    assert!(watch.posting(|| Ok(())).is_err());
    assert!(watch.seen().blind);
    // An answer to a question forgives input, and gives the hooks no sight.
    watch.forget();
    assert!(watch.seen().blind);
}

#[test]
fn an_event_without_the_mark_is_not_offhands() {
    let _alone = alone();
    // The person's own, another program's, and one that carries the number
    // without Windows saying it was injected.
    for (injected, extra) in [(false, 0), (true, 0), (true, MARK + 1), (false, MARK)] {
        let judged = |kind, moves| judge(injected, extra, kind, moves);
        assert_eq!(judged(Kind::Act, false), Verdict::Person);
        assert_eq!(judged(Kind::Act, true), Verdict::Person);
        assert_eq!(judged(Kind::Move, true), Verdict::Person);
        assert_eq!(
            judged(Kind::Move, false),
            Verdict::Ignored,
            "a bumped mouse"
        );
        // The press was counted, or came before the watch looked.
        assert_eq!(judged(Kind::Release, false), Verdict::Ignored);
        assert_eq!(judged(Kind::Release, true), Verdict::Ignored);
    }
}

#[test]
fn a_mouse_message_is_a_move_a_release_or_an_act() {
    assert_eq!(mouse_kind(WM_MOUSEMOVE), Kind::Move);
    for up in [WM_LBUTTONUP, WM_RBUTTONUP, WM_MBUTTONUP, WM_XBUTTONUP] {
        assert_eq!(mouse_kind(up), Kind::Release, "{up}");
    }
    let acts = [
        WM_LBUTTONDOWN,
        WM_RBUTTONDOWN,
        WM_MBUTTONDOWN,
        WM_XBUTTONDOWN,
        WM_MOUSEWHEEL,
        WM_MOUSEHWHEEL,
    ];
    for act in acts {
        assert_eq!(mouse_kind(act), Kind::Act, "{act}");
    }
}

#[test]
fn every_event_offhand_posts_carries_the_mark() {
    let pointer = mouse(Default::default());
    assert_eq!(pointer.r#type, INPUT_MOUSE);
    // SAFETY: `mouse` filled the mouse field of the union.
    assert_eq!(unsafe { pointer.Anonymous.mi }.dwExtraInfo, MARK);
    let key = keyboard(Default::default());
    assert_eq!(key.r#type, INPUT_KEYBOARD);
    // SAFETY: `keyboard` filled the keyboard field of the union.
    assert_eq!(unsafe { key.Anonymous.ki }.dwExtraInfo, MARK);
}

#[test]
fn forgetting_forgives_what_came_before_and_loses_nothing_after() {
    let _alone = alone();
    // A watch with no hooks: the test notes what a hook would.
    let mut watch = InputWatch::begin(true, || Ok(())).expect("a watch with no hooks starts");
    assert_eq!(watch.seen().latest, None);
    note(Verdict::Person);
    assert!(watch.seen().latest.is_some());
    // Their answer to a question, well before the question is over.
    sleep(Duration::from_millis(2));
    watch.forget();
    assert_eq!(watch.seen().latest, None, "the answer is forgiven");

    // An event right after a `forget` is stamped in its very microsecond
    // more often than not, and counts every time.
    for round in 0..10_000 {
        watch.forget();
        note(Verdict::Person);
        let seen = watch.seen();
        let counts = seen.latest.is_some_and(|at| at >= seen.since);
        assert!(counts, "round {round}: an event after the forget was lost");
    }
}

#[test]
fn a_post_has_the_time_the_setting_gives_it_to_reach_the_watch() {
    let _alone = alone();
    let watch = InputWatch::begin(true, || Ok(())).expect("a watch with no hooks starts");
    // No hook is there, so nothing of offhand's own is ever seen.
    see_within(40);
    let start = Instant::now();
    let error = watch.posting(|| Ok(())).expect_err("nobody saw it");
    let took = start.elapsed();
    see_within(Drive::default().seen_millis);
    assert!(took >= Duration::from_millis(40), "{took:?}");
    assert!(
        error.message.contains("within 40 ms (drive.seen_millis)"),
        "{error}"
    );
    // One that a hook sees is let through, however short the time.
    let seen = watch.posting(|| {
        note(Verdict::Own);
        Ok(())
    });
    assert_eq!(seen, Ok(()));
}
