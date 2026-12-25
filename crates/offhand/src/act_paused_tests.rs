//! What `offhand act` says of a batch in which the person took their mouse.

use crate::act_tests::{act, observed};
use crate::test_desktop::desktop;

/// The person takes the mouse 300 ms into the batch, the default grace
/// time: the command reports the pause as a batch that stopped.
#[test]
fn the_persons_own_input_ends_a_drive_batch_as_a_stop_does() {
    let mut platform = desktop();
    let (mark, _) = observed(&mut platform, &[]);
    let at = std::time::Duration::from_millis(300);
    platform.person().acts_after(0, at);
    let options = ["--mode", "drive", "--window", "103", "--snapshot", &mark];
    let lines = ["type \"hi\"", "click #2"];
    let ran = act(&mut platform, &[&options[..], &lines[..]].concat()).unwrap();
    assert!(ran.stopped() && platform.received().is_empty());
    let paused = "drive on the person's desktop: ran 0 lines\nline 1 stopped the batch: refused: \
                  input that offhand did not post was seen: the person at the machine used their \
                  own mouse or keyboard, or another program posted input. The session is paused \
                  and runs no line until the person says it may go on\ndropped 1 line\n";
    assert_eq!(ran.to_text(), paused);
    assert_eq!(ran.to_json()["paused"], true);
}

/// The person takes the mouse while the last event goes out: the line ran, and
/// the result says that the session is paused, once, in text and in JSON.
#[test]
fn a_batch_whose_last_look_paused_the_session_says_so() {
    let mut platform = desktop();
    let (mark, _) = observed(&mut platform, &[]);
    let at = std::time::Duration::from_millis(300);
    // Two looks of the line and one before each character.
    platform.person().acts_after(2 + 2, at);
    let options = ["--mode", "drive", "--window", "103", "--snapshot", &mark];
    let ran = act(&mut platform, &[&options[..], &["type \"hi\""]].concat()).unwrap();
    assert!(!ran.stopped());
    let paused = "drive on the person's desktop: ran 1 line\nno screen change seen in 3 looks\n\
                  the session is now paused: input that offhand did not post was seen: the \
                  person at the machine used their own mouse or keyboard, or another program \
                  posted input. The session is paused and runs no line until the person says it \
                  may go on\n";
    assert_eq!(ran.to_text(), paused);
    assert_eq!(ran.to_json()["paused"], true);
    // A batch that paused nothing has no such key.
    let ran = act(&mut platform, &[&options[..], &["wait 1"]].concat()).unwrap();
    assert_eq!(ran.to_json().get("paused"), None);
}
