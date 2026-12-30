//! What of a drawing shows while a question of offhand has its turn, and after
//! it. No window is made: the layers are what the windows of two platforms
//! hold, and the turn has a name of its own, so no real question counts.

use std::sync::mpsc::{self, Sender};
use std::thread::{JoinHandle, spawn};
use std::time::{Duration, Instant};

use offhand_core::config::Corner;
use offhand_core::perception::Bounds;
use offhand_core::platform::{At, Brief, Colour, Drawing, Form, Label};
use windows::core::{HSTRING, PCWSTR};

use super::layer::{LOOK, Layer};
use crate::dialog::{Turn, taken};

/// What a session hands its platform: a frame of offhand's own, which stays,
/// and under it a text of the agent's that goes after `stays`.
fn drawing(says: &str, stays: Duration) -> Drawing {
    let frame = Bounds {
        x: 10,
        y: 10,
        width: 80,
        height: 4,
    };
    let said = Label {
        text: says.to_owned(),
        colour: Colour::Green,
        at: At::Corner(Corner::BottomLeft),
    };
    Drawing {
        forms: vec![Form {
            colour: Colour::Blue,
            parts: vec![frame],
        }],
        labels: Vec::new(),
        brief: Some(Brief {
            forms: Vec::new(),
            labels: vec![said],
            stays,
        }),
    }
}

/// A question that has the turn `name` from when this returns, on a thread of
/// its own as a platform asks one, until it is told to end.
fn question(name: &HSTRING) -> (Sender<()>, JoinHandle<()>) {
    let (ends, ended) = mpsc::channel::<()>();
    let (has, had) = mpsc::channel();
    let name = name.clone();
    let asking = spawn(move || {
        let wait = Instant::now() + Duration::from_secs(5);
        let turn = Turn::take(PCWSTR(name.as_ptr()), wait);
        let turn = turn.expect("Windows has turns").expect("nobody has it");
        _ = has.send(());
        _ = ended.recv();
        drop(turn);
    });
    had.recv().expect("the question has its turn");
    (ends, asking)
}

#[test]
fn nothing_two_platforms_drew_shows_while_a_question_of_any_has_its_turn() {
    let name = format!("Local\\offhand test drawings {}", std::process::id());
    let name = HSTRING::from(name);
    let asked = || taken(PCWSTR(name.as_ptr()));
    let (long, short) = (Duration::from_secs(30), Duration::from_secs(2));
    let start = Instant::now();
    let after = |millis: u64| start + Duration::from_millis(millis);
    let (mut one, mut other) = (Layer::default(), Layer::default());
    let first = drawing("agent: Saving the file", long);
    assert_eq!(one.takes(&first, asked(), start), first);
    let passing = drawing("agent: Nearly done", short);
    assert_eq!(other.takes(&passing, asked(), start), passing);
    assert_eq!(one.looks(asked(), after(50)), None, "nothing changed");

    // The session of neither asks: each sees the turn at its next look.
    let (ends, asking) = question(&name);
    assert_eq!(one.looks(asked(), after(100)), Some(Drawing::default()));
    assert_eq!(other.looks(asked(), after(100)), Some(Drawing::default()));
    // Nothing new is drawn meanwhile,
    let more = drawing("agent: One more step", long);
    assert_eq!(one.takes(&more, asked(), after(1000)), Drawing::default());
    // and what has its time over then changes nothing on the screen.
    assert_eq!(other.looks(asked(), after(3000)), None);

    drop(ends);
    asking.join().expect("the question ends");
    // Back after it, without what had its time.
    assert_eq!(one.looks(asked(), after(4000)), Some(more));
    let left = passing.left(Duration::MAX);
    assert_eq!(left.brief, None);
    assert_eq!(other.looks(asked(), after(4000)), Some(left));
    assert_eq!(other.looks(asked(), after(4050)), None);
}

#[test]
fn what_goes_by_itself_is_gone_at_the_first_look_after_its_time() {
    let start = Instant::now();
    let stays = Duration::from_secs(2);
    let mut layer = Layer::default();
    let both = drawing("agent: Saving the file", stays);
    assert_eq!(layer.takes(&both, false, start), both);
    assert_eq!(layer.looks(false, start + stays - LOOK), None);
    let left = both.left(Duration::MAX);
    assert_eq!(layer.looks(false, start + stays), Some(left.clone()));
    assert_eq!(layer.looks(false, start + stays + LOOK), None);
    // One whose end no clock can tell is not shown at all.
    let endless = drawing("agent: Saving the file", Duration::MAX);
    assert_eq!(layer.takes(&endless, false, start), left);
}
