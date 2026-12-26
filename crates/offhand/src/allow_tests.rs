//! `offhand allow`, on a scripted desktop.

use std::cell::Cell;
use std::time::{Duration, Instant};

use offhand_core::error::ErrorCode;
use offhand_core::platform::fake::FakePlatform;
use offhand_core::platform::{Answer, MadeBy, WindowHandle};

use crate::agents::halt;
use crate::agents_tests::Scratch;
use crate::allow::run;
use crate::args::{AllowArgs, Pick};
use crate::test_desktop::desktop;

/// A desktop whose person says `answer`, and the line that asks them.
fn asked(answer: Answer) -> (FakePlatform, AllowArgs) {
    let mut platform = desktop();
    platform.set_made_by(WindowHandle(103), MadeBy::Process { id: 4, started: 9 });
    platform.answer(answer);
    let args = AllowArgs {
        pick: Pick::App("mail".to_owned()),
        minutes: 60,
        ..AllowArgs::default()
    };
    (platform, args)
}

#[test]
fn a_yes_is_told_only_after_the_person_gave_it_and_the_stop_key_ends_it() {
    let scratch = Scratch::new("allow");
    for (answer, code, wanted) in [
        (Answer::No, ErrorCode::NeedsConfirm, false),
        (Answer::Yes, ErrorCode::Refused, true),
    ] {
        let (mut platform, args) = asked(answer);
        let now = Instant::now();
        platform.press(&[now, now + Duration::from_millis(50)]);
        let told = Cell::new(false);
        let ended = run(&args, &scratch.config(), &mut platform, |ahead, holds| {
            assert_eq!(ahead.window, WindowHandle(103));
            assert!(!holds.now(), "nobody looks for its end yet");
            told.set(true);
            Ok(())
        });
        assert_eq!(ended.unwrap_err().code, code);
        assert_eq!(told.get(), wanted, "{answer:?}");
        assert_eq!(platform.asked().len(), 1);
    }
}

#[test]
fn it_is_in_the_list_before_the_yes_counts_and_a_stop_from_outside_ends_it() {
    let scratch = Scratch::new("allow-listed");
    let (mut platform, args) = asked(Answer::Yes);
    let ended = run(&args, &scratch.config(), &mut platform, |_, _| {
        let (text, _) = scratch.show();
        assert!(text.starts_with("1 \"allow\" "), "{text}");
        assert!(text.contains("window \"mail\""), "{text}");
        halt(&scratch.halt(Some(1))).unwrap();
        Ok(())
    });
    assert!(ended.unwrap_err().message.contains("offhand stop"));
}

#[test]
fn a_yes_that_nobody_could_stop_is_not_told() {
    let scratch = Scratch::new("allow-unlisted");
    let open = scratch.shut();
    let (mut platform, args) = asked(Answer::Yes);
    let ended = run(&args, &scratch.config(), &mut platform, |_, _| {
        panic!("it is in no list")
    });
    assert_eq!(ended.unwrap_err().code, ErrorCode::Refused);
    open();
}
