//! What there is of a drawing while offhand asks the person a question, over
//! a real X screen: of the platform that asks, of another, and of another
//! offhand that is stopped. Ignored by default; `platform_tests` says how to
//! run them.

use std::process::{Command, Stdio};
use std::thread::{sleep, spawn};
use std::time::Duration;

use offhand_core::modes::Mode;
use offhand_core::platform::{Answer, Colour, Drawing, Form, Platform, frame};

use crate::LinuxPlatform;
use crate::dialog_live_support::{ask, dialog, reach, unmanaged};
use crate::drawn::Drawn;
use crate::drawn_agent_tests::{AROUND, agents_drawing, came, said};
use crate::overlay;
use crate::platform_tests::{PATIENCE, Started, platform, turn, wait_for};

#[test]
#[ignore = "draws over the X display and starts a question window on it with no window manager"]
fn nothing_is_drawn_while_a_question_shows_and_the_drawing_is_back_after_it() {
    let _turn = turn();
    let own = reach();
    unmanaged(&own);
    let wait = Duration::from_millis(1500);
    let asked = spawn(move || {
        let mut platform = wait_for(|| LinuxPlatform::new(PATIENCE).ok()).expect("a platform");
        let own = reach();
        let over = || overlay::all(&own).expect("the overlays").len();
        let drawing = agents_drawing(Mode::Guide);
        platform.draw(&drawing).expect("it is drawn");
        let drawn = over();
        let question = "offhand test: a question while a drawing is on the screen";
        let answer = platform.confirm(question, wait);
        // The question's window may go a moment after its answer.
        let back = came(|| over() == drawn);
        platform
            .draw(&Drawing::default())
            .expect("it is taken away");
        (drawn, answer, back, over())
    });
    let window = wait_for(|| dialog(&own)).expect("the question window opens");
    let beside = overlay::all(&own).expect("the overlays").len();
    let (drawn, answer, back, left) = asked.join().expect("the question ends");
    assert_eq!(drawn, 6, "the drawing shows before the question");
    assert_eq!(beside, 0, "no drawing shows while the question does");
    assert_eq!(left, 0, "it is gone");
    assert!(matches!(answer, Ok(Answer::TimedOut)), "{answer:?}");
    assert!(
        back,
        "the drawing is back after the question, window {window}"
    );
}

#[test]
#[ignore = "draws over the X display and starts a question window on it with no window manager"]
fn nothing_another_platform_drew_shows_while_one_asks_and_it_is_back_after() {
    let _turn = turn();
    let own = reach();
    unmanaged(&own);
    let over = || overlay::all(&own).expect("the overlays").len();
    // What a second session of this offhand drew: a frame that stays, and
    // what goes by itself after two seconds.
    let mut other = platform();
    let drawing = Drawing {
        forms: vec![Form {
            colour: Colour::Orange,
            parts: frame(AROUND),
        }],
        labels: Vec::new(),
        brief: Some(said(Duration::from_secs(2))),
    };
    other.draw(&drawing).expect("it is drawn");
    assert_eq!(over(), 3, "all of it shows before the question");
    let question = "offhand test: a question while another session has a drawing on the screen";
    let asked = ask(question, Duration::from_secs(4));
    let window = wait_for(|| dialog(&own)).expect("the question window opens");
    let hidden = came(|| over() == 0);
    // Nothing new is drawn meanwhile.
    other.draw(&drawing).expect("it is taken");
    sleep(Duration::from_millis(300));
    let unseen = over() == 0 && dialog(&own) == Some(window);
    let (answer, _) = asked.join().expect("the question ends");
    // The time of what goes by itself was over while the question showed.
    let back = came(|| over() == 1);
    other.draw(&Drawing::default()).expect("it is taken away");
    assert_eq!(over(), 0);
    assert!(matches!(answer, Ok(Answer::TimedOut)), "{answer:?}");
    assert!(
        hidden,
        "what another platform drew is hidden while one asks"
    );
    assert!(unseen, "what it draws meanwhile does not show");
    assert!(
        back,
        "what stays of it is back after the question, and no more"
    );
}

/// Set for the child of the test below, which draws and waits to be killed.
const DRAWS: &str = "OFFHAND_TEST_DRAWS_AND_WAITS";
const THIS: &str = "drawn_asked_tests::a_question_unmaps_what_another_offhand_drew_that_is_stopped";

#[test]
#[ignore = "starts itself again to draw over the X display, and starts a question window on it \
            with no window manager"]
fn a_question_unmaps_what_another_offhand_drew_that_is_stopped() {
    if std::env::var_os(DRAWS).is_some() {
        // The other offhand: it draws, and waits to be killed.
        let mut drawn = Drawn::new(PATIENCE).expect("a connection to draw over");
        let drawing = agents_drawing(Mode::Guide);
        drawn.draw(&drawing).expect("it is drawn");
        sleep(Duration::from_secs(60));
        return;
    }
    let _turn = turn();
    let own = reach();
    unmanaged(&own);
    let over = || overlay::all(&own).expect("the overlays").len();
    let other = Command::new(std::env::current_exe().expect("this program"))
        .args(["--ignored", "--exact", THIS, "--nocapture"])
        .env(DRAWS, "1")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let other = Started(other.expect("this program starts again"));
    let told = |signal: &str| {
        let id = other.0.id().to_string();
        let sent = Command::new("kill").args([signal, &id]).status();
        assert!(sent.expect("kill runs").success(), "{signal}");
    };
    let drew = wait_for(|| (over() == 6).then_some(()));
    drew.expect("the other offhand draws");
    // It is stopped: it looks no more, and does nothing the server asks.
    told("-STOP");
    let question = "offhand test: a question while another offhand, which is stopped, has a \
                    drawing on the screen";
    let asked = ask(question, Duration::from_secs(2));
    let window = wait_for(|| dialog(&own)).expect("the question window opens");
    let beside = over();
    let (answer, _) = asked.join().expect("the question ends");
    // Nothing maps it again but the one that drew it.
    sleep(Duration::from_millis(500));
    let after = over();
    told("-CONT");
    let back = came(|| over() == 6);
    drop(other);
    assert_eq!(
        beside, 0,
        "nothing of it shows while the question does, window {window}"
    );
    assert!(matches!(answer, Ok(Answer::TimedOut)), "{answer:?}");
    assert_eq!(after, 0, "nor after, while it is stopped");
    assert!(back, "its own look maps it again once it runs");
}
