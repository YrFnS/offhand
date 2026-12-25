//! What Windows calls before it ends a program that holds a key down.

use std::thread;
use std::time::{Duration, Instant};

use offhand_core::actions::Key;
use offhand_core::error::ErrorCode;
use offhand_core::platform::{InputEvent, InputKey};

use crate::ending::{asked, looked, posting};

#[test]
#[ignore = "every watch of this process says for a moment that the process ends"]
fn an_end_waits_for_the_last_release() {
    let key = InputKey::Key(Key::Char('w'));
    let post = |event: InputEvent| posting(&event, || Ok(())).expect("posted");
    let ends = || {
        // SAFETY: the function takes a number and no pointer.
        thread::spawn(|| unsafe { asked(0) }.as_bool())
    };
    post(InputEvent::KeyDown(key));
    looked().expect("nobody asked");
    let end = ends();
    let until = Instant::now() + Duration::from_secs(2);
    let told = loop {
        if let Err(told) = looked() {
            break told;
        }
        assert!(Instant::now() < until, "it is told");
    };
    assert_eq!(told.code, ErrorCode::Refused);
    thread::sleep(Duration::from_millis(100));
    assert!(!end.is_finished(), "it waits");
    post(InputEvent::KeyUp(key));
    assert!(!end.join().expect("it returns"), "Windows goes on to end");
    looked().expect("nothing is down any more");
    // With nothing down it does not wait.
    let began = Instant::now();
    ends().join().expect("it returns");
    assert!(began.elapsed() < Duration::from_secs(1));
    post(InputEvent::KeyDown(key));
    post(InputEvent::KeyUp(key));
    looked().expect("the one before is forgotten");
}
