//! The question's own rules: which click is an answer, whose input counts,
//! and which messages are looked at. The one window those tests make is
//! never shown. The question on a screen is in `dialog::shown_tests`.

use std::time::Duration;

use offhand_core::platform::Answer;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Input::{
    IMDT_KEYBOARD, IMDT_MOUSE, IMDT_PEN, IMDT_TOUCH, IMDT_TOUCHPAD, IMDT_UNAVAILABLE, IMO_HARDWARE,
    IMO_INJECTED, IMO_SYSTEM, IMO_UNAVAILABLE, INPUT_MESSAGE_SOURCE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, MSG, PM_QS_PAINT, PM_QS_POSTMESSAGE, PM_QS_SENDMESSAGE,
    PostMessageW, PostQuitMessage, WINDOW_EX_STYLE, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_QUIT,
    WS_POPUP,
};
use windows::core::w;

use crate::dialog::{
    Button, CLASS, Click, GRACE, INPUT, Verdict, after, class, judge, next, quits, real, source,
};

const LATE: Duration = Duration::from_secs(2);

/// The mouse of the machine.
const MOUSE: INPUT_MESSAGE_SOURCE = INPUT_MESSAGE_SOURCE {
    deviceType: IMDT_MOUSE,
    originId: IMO_HARDWARE,
};

/// The mouse a program plays.
const POSTED: INPUT_MESSAGE_SOURCE = INPUT_MESSAGE_SOURCE {
    deviceType: IMDT_MOUSE,
    originId: IMO_INJECTED,
};

fn press(on: Option<Button>) -> Click {
    Click {
        release: false,
        from: MOUSE,
        on,
        after: LATE,
    }
}

fn release(on: Option<Button>) -> Click {
    Click {
        release: true,
        ..press(on)
    }
}

/// What a press and then a release are to a question nothing is pressed in.
fn clicked(down: Click, up: Click) -> Option<Answer> {
    let mut pressed = None;
    let down = judge(&mut pressed, down);
    assert!(
        !matches!(down, Verdict::Answers(_)),
        "a press alone: {down:?}"
    );
    answer(judge(&mut pressed, up))
}

fn answer(verdict: Verdict) -> Option<Answer> {
    if let Verdict::Answers(answer) = verdict {
        Some(answer)
    } else {
        None
    }
}

#[test]
fn a_press_and_its_release_inside_one_button_answer_and_nothing_else_does() {
    let (yes, no) = (Some(Button::Yes), Some(Button::No));
    assert_eq!(clicked(press(yes), release(yes)), Some(Answer::Yes));
    assert_eq!(clicked(press(no), release(no)), Some(Answer::No));
    // Dragged from one button to the other, off a button, or onto one.
    for (down, up) in [(yes, no), (no, yes), (yes, None), (None, yes), (None, None)] {
        assert_eq!(clicked(press(down), release(up)), None, "{down:?} {up:?}");
    }
    // A release with no press before it, and one after a click that ended.
    let mut pressed = None;
    let none = Verdict::NoPressThere;
    assert_eq!(judge(&mut pressed, release(yes)), none);
    assert_eq!(judge(&mut pressed, press(yes)), Verdict::Held(Button::Yes));
    assert_eq!(judge(&mut pressed, release(None)), Verdict::OffTheButtons);
    assert_eq!(
        judge(&mut pressed, release(yes)),
        none,
        "that press is over"
    );
    // A second press takes the place of the first.
    assert_eq!(judge(&mut pressed, press(yes)), Verdict::Held(Button::Yes));
    assert_eq!(judge(&mut pressed, press(None)), Verdict::OffTheButtons);
    assert_eq!(judge(&mut pressed, release(yes)), none);
}

/// Each press and release gets the one reason it was dropped for. Whose it
/// was is asked last: "not from a device" says it was in time and on a
/// button.
#[test]
fn what_is_dropped_says_why_and_the_device_is_asked_last() {
    let (yes, no) = (Some(Button::Yes), Some(Button::No));
    let at = |click: Click, after| Click { after, ..click };
    let posted = |click: Click| Click {
        from: POSTED,
        ..click
    };
    let unnamed = |click: Click| Click {
        from: INPUT_MESSAGE_SOURCE::default(),
        ..click
    };
    let just_before = GRACE - Duration::from_millis(1);
    for click in [press(yes), release(yes), press(no), release(None)] {
        let mut pressed = None;
        let early = [at(click, Duration::ZERO), at(posted(click), just_before)];
        for early in early {
            assert_eq!(judge(&mut pressed, early), Verdict::TooEarly, "{early:?}");
        }
    }
    for click in [press(yes), release(yes), press(no), release(no)] {
        let mut pressed = None;
        for from in [posted(click), at(posted(click), GRACE), unnamed(click)] {
            let verdict = judge(&mut pressed, from);
            assert_eq!(verdict, Verdict::NotFromADevice, "{from:?}");
        }
    }
    for click in [press(None), release(None)] {
        let mut pressed = None;
        for off in [click, posted(click)] {
            assert_eq!(judge(&mut pressed, off), Verdict::OffTheButtons, "{off:?}");
        }
    }
    let mut pressed = None;
    assert_eq!(judge(&mut pressed, press(no)), Verdict::Held(Button::No));
    assert_eq!(judge(&mut pressed, release(yes)), Verdict::NoPressThere);
    assert_eq!(judge(&mut pressed, press(yes)), Verdict::Held(Button::Yes));
    let yes_said = Verdict::Answers(Answer::Yes);
    assert_eq!(judge(&mut pressed, at(release(yes), GRACE)), yes_said);
}

#[test]
fn a_press_right_after_the_window_opened_is_ignored_and_its_release_with_it() {
    let yes = Some(Button::Yes);
    let early = |click: Click, after| Click { after, ..click };
    let just_before = GRACE - Duration::from_millis(1);
    for after in [Duration::ZERO, just_before] {
        let down = early(press(yes), after);
        assert_eq!(clicked(down, release(yes)), None, "{after:?}");
    }
    assert_eq!(
        clicked(early(press(yes), GRACE), early(release(yes), GRACE)),
        Some(Answer::Yes)
    );
}

/// A press is as old as Windows stamped it, however late it is read.
#[test]
fn a_press_is_timed_by_when_it_happened_and_not_by_when_it_was_read() {
    let read = Duration::from_secs(3);
    let millis = Duration::from_millis;
    assert_eq!(after(1000, 1100, read), millis(100), "read late");
    assert_eq!(after(1000, 1500, read), GRACE);
    assert_eq!(after(1000, 1000, read), Duration::ZERO);
    assert_eq!(after(1000, 900, read), Duration::ZERO, "from before it");
    // The clock of Windows starts again.
    assert_eq!(after(u32::MAX - 99, 100, read), millis(200));
    assert_eq!(after(100, u32::MAX - 99, read), Duration::ZERO);
    // No stamp makes a press older than the window has been shown.
    assert_eq!(after(1000, 9000, millis(40)), millis(40));
    // So a press from the first moment is ignored whenever it is read.
    let early = Click {
        after: after(1000, 1100, read),
        ..press(Some(Button::Yes))
    };
    assert_eq!(clicked(early, release(Some(Button::Yes))), None);
}

#[test]
fn what_no_person_did_is_ignored_and_is_no_answer_either() {
    let (yes, no) = (Some(Button::Yes), Some(Button::No));
    let posted = |click: Click| Click {
        from: POSTED,
        ..click
    };
    for on in [yes, no] {
        assert_eq!(clicked(posted(press(on)), posted(release(on))), None);
        assert_eq!(clicked(posted(press(on)), release(on)), None);
        assert_eq!(clicked(press(on), posted(release(on))), None);
    }
    // The person's own click still counts beside what a program posts, and
    // a press of a program's ends the person's.
    let (mut pressed, not_theirs) = (None, Verdict::NotFromADevice);
    assert_eq!(judge(&mut pressed, press(yes)), Verdict::Held(Button::Yes));
    assert_eq!(judge(&mut pressed, posted(release(yes))), not_theirs);
    let yes_said = Verdict::Answers(Answer::Yes);
    assert_eq!(judge(&mut pressed, release(yes)), yes_said);
    assert_eq!(judge(&mut pressed, press(yes)), Verdict::Held(Button::Yes));
    assert_eq!(judge(&mut pressed, posted(press(yes))), not_theirs);
    assert_eq!(judge(&mut pressed, release(yes)), Verdict::NoPressThere);
}

#[test]
fn only_a_mouse_or_a_touchpad_of_the_machine_is_the_persons() {
    assert!(real(IMDT_MOUSE, IMO_HARDWARE));
    assert!(real(IMDT_TOUCHPAD, IMO_HARDWARE));
    for origin in [IMO_INJECTED, IMO_SYSTEM, IMO_UNAVAILABLE] {
        assert!(!real(IMDT_MOUSE, origin), "{origin:?}");
        assert!(!real(IMDT_TOUCHPAD, origin), "{origin:?}");
    }
    for device in [IMDT_KEYBOARD, IMDT_TOUCH, IMDT_PEN, IMDT_UNAVAILABLE] {
        assert!(!real(device, IMO_HARDWARE), "{device:?}");
    }
}

/// The question looks only at what `next(INPUT)` gives it. A click another
/// program posts to its window is not among that, and Windows names no
/// device for it.
#[test]
fn a_click_that_a_program_posts_is_not_among_the_input_and_has_no_device() {
    class().expect("Windows registers the question's class");
    // SAFETY: the class is registered just above and the title is a
    // constant; every other argument is a value or none.
    let made = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASS,
            w!("offhand"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            None,
            None,
        )
    };
    let made = made.expect("a window that is never shown");
    for message in [WM_LBUTTONDOWN, WM_LBUTTONUP] {
        // SAFETY: the window is this thread's own, and the message carries
        // numbers and no pointer.
        unsafe { PostMessageW(Some(made), message, WPARAM(1), LPARAM(0)) }.expect("it is posted");
    }
    assert!(next(INPUT).is_none(), "no input waits");
    for message in [WM_LBUTTONDOWN, WM_LBUTTONUP] {
        let posted = next(PM_QS_POSTMESSAGE).expect("what was posted waits elsewhere");
        assert_eq!((posted.hwnd, posted.message), (made, message));
        let from = source();
        assert!(!real(from.deviceType, from.originId), "{from:?}");
        assert_eq!(from, INPUT_MESSAGE_SOURCE::default(), "no device named");
    }
    assert!(next(PM_QS_POSTMESSAGE).is_none());
    // SAFETY: this thread made the window just above.
    unsafe { DestroyWindow(made) }.expect("it is there");
}

/// A request to end the thread is no input either. Wherever it is read,
/// it ends the question and is put back for the loop around it.
#[test]
fn a_request_to_end_the_thread_is_read_with_what_is_posted_and_put_back() {
    // SAFETY: the call takes a number and no pointer.
    unsafe { PostQuitMessage(7) };
    assert!(next(INPUT).is_none(), "it is not among the input");
    let rest = PM_QS_POSTMESSAGE | PM_QS_PAINT | PM_QS_SENDMESSAGE;
    let request = next(rest).expect("it waits with what was posted");
    assert_eq!((request.message, request.wParam.0), (WM_QUIT, 7));
    assert!(quits(&request));
    let again = next(rest).expect("it was put back");
    assert_eq!((again.message, again.wParam.0), (WM_QUIT, 7));
    assert!(!quits(&MSG::default()), "another message ends nothing");
    assert!(next(rest).is_none(), "and puts nothing back");
}
