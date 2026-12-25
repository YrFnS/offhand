//! The `[watch]` settings are a contract: their names, defaults and bounds.

use std::time::{Duration, Instant};

use offhand_core::actions::Key;
use offhand_core::config::{Config, Corner, Watch, WatchNow};
use offhand_core::desktop::Shown;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::fake::FakePlatform;
use offhand_core::platform::{
    Answer, CaptureTarget, ElementAction, ElementHandle, InputEvent, PersonWatch, Platform,
    RawElement, Window, WindowHandle,
};

#[test]
fn the_defaults_show_the_agents_own_desktop_and_the_golden_file_names_each() {
    let config = Config::from_toml("").expect("an empty config is valid");
    let watch = Watch {
        show: true,
        refresh_millis: 250,
        side_pixels: 360,
        corner: Corner::BottomRight,
        on_top: true,
        file: None,
    };
    assert_eq!(config.watch, watch);
    let golden = include_str!("golden/defaults.toml");
    let golden: toml::Table = golden.parse().expect("the golden defaults are TOML");
    let named = golden.get("watch").and_then(toml::Value::as_table);
    assert_eq!(named.map(toml::Table::len), Some(5));
}

#[test]
fn a_file_turns_the_watch_window_off_and_moves_it() {
    let text = "[watch]\nshow = false\ncorner = \"top-left\"\non_top = false\nside_pixels = 480\n";
    let watch = Config::from_toml(text).expect("a valid config").watch;
    assert!(!watch.show && !watch.on_top);
    assert_eq!((watch.corner, watch.side_pixels), (Corner::TopLeft, 480));
    assert_eq!(watch.refresh_millis, Watch::default().refresh_millis);
    for (name, corner) in [
        ("top-right", Corner::TopRight),
        ("bottom-left", Corner::BottomLeft),
        ("bottom-right", Corner::BottomRight),
    ] {
        let text = format!("[watch]\ncorner = \"{name}\"");
        assert_eq!(Config::from_toml(&text).map(|c| c.watch.corner), Ok(corner));
    }
}

#[test]
fn a_window_that_is_there_goes_by_what_the_file_says_now() {
    let file = std::env::temp_dir().join(format!("offhand-watch-now-{}.toml", std::process::id()));
    let write = |text: &str| std::fs::write(&file, text).expect("the file is written");
    let mut watch = WatchNow::new(Watch {
        file: Some(file.clone()),
        ..Watch::default()
    });
    // Not there yet, and then there with nothing about it.
    assert!(!watch.look());
    write("[drive]\n");
    assert!(!watch.look());

    write("[watch]\ncorner = \"top-left\"\nside_pixels = 480\n");
    assert!(watch.look(), "another corner and size");
    assert!(!watch.look(), "the same file again");
    let now = watch.now();
    assert_eq!((now.corner, now.side_pixels), (Corner::TopLeft, 480));

    // Whether the person sees it stays, whoever edits the file.
    write("[watch]\nshow = false\non_top = false\nrefresh_millis = 900\n");
    assert!(watch.look(), "the corner and the size are the default ones");
    let first = Watch {
        file: Some(file.clone()),
        ..Watch::default()
    };
    assert_eq!(*watch.now(), first);

    // A file that offhand would refuse, and one that is gone: as it was.
    write("[watch]\ncorner = \"top-left\"\nside_pixels = 1\n");
    assert!(!watch.look());
    std::fs::remove_file(&file).expect("the file is removed");
    assert!(!watch.look());
    assert_eq!(*watch.now(), first);
    write("[watch]\ncorner = \"top-right\"\n");
    assert!(watch.look() && watch.now().corner == Corner::TopRight);
    std::fs::remove_file(&file).expect("the file is removed");

    // With no file to look at there is nothing to go by.
    assert!(!WatchNow::new(Watch::default()).look());
}

#[test]
fn each_number_is_held_to_its_bounds_by_name() {
    for (key, least, most) in [("refresh_millis", 50, 1000), ("side_pixels", 200, 4000)] {
        for inside in [least, most] {
            let text = format!("[watch]\n{key} = {inside}");
            assert!(Config::from_toml(&text).is_ok(), "{text}");
        }
        for outside in [0, least - 1, most + 1] {
            let error = Config::from_toml(&format!("[watch]\n{key} = {outside}"))
                .expect_err("a value out of bounds is refused");
            assert_eq!(error.code, ErrorCode::InvalidConfig);
            assert_eq!(
                error.message,
                format!("watch.{key} must be at least {least} and at most {most}")
            );
        }
    }
}

#[test]
fn a_corner_that_is_none_and_a_key_that_is_none_are_errors() {
    for text in [
        "[watch]\ncorner = \"middle\"",
        "[watch]\ncorner = \"BottomRight\"",
        "[watch]\nshown = true",
        "[watch]\nshow = \"no\"",
    ] {
        let error = Config::from_toml(text).expect_err("not a watch setting");
        assert_eq!(error.code, ErrorCode::InvalidConfig, "{text}");
    }
}

#[test]
fn what_is_said_of_the_watch_window_is_one_sentence_each() {
    assert_eq!(
        Shown::Yes.said(),
        "the person is shown this desktop in a watch window on theirs"
    );
    assert_eq!(
        Shown::Off.said(),
        "the person is not shown this desktop: the watch window is turned off, by watch.show in \
         the config or by --no-watch"
    );
    assert_eq!(
        Shown::AtFirstOpen.said(),
        "nothing was opened here yet: the person is shown this desktop, in a watch window on \
         theirs, from the first `open` on"
    );
    let failed = Shown::Failed("Windows could not make the watch window: no".to_owned());
    assert_eq!(
        failed.said(),
        "the person is not shown this desktop: Windows could not make the watch window: no"
    );
    assert_eq!(
        Shown::Lost.said(),
        "the person is not shown this desktop: the watch window was there, is lost, and has not \
         been put back"
    );
}

#[test]
fn what_is_shown_now_is_the_platforms_answer_now_and_not_what_was_true_at_the_start() {
    // A watch window that was there: lost when the answer is no, and found
    // again when it is yes.
    assert_eq!(Shown::Yes.now(true), Shown::Yes);
    assert_eq!(Shown::Yes.now(false), Shown::Lost);
    assert_eq!(Shown::Lost.now(false), Shown::Lost);
    assert_eq!(Shown::Lost.now(true), Shown::Yes);
    // One that was turned off or never made is not there, whatever is said.
    let failed = || Shown::Failed("no".to_owned());
    for answer in [true, false] {
        assert_eq!(Shown::Off.now(answer), Shown::Off);
        // Nor is one that is still to come.
        assert_eq!(Shown::AtFirstOpen.now(answer), Shown::AtFirstOpen);
        assert_eq!(failed().now(answer), failed());
    }
}

/// A platform that has only what the trait makes it have, and of that
/// nothing works.
struct Bare;

fn none<T>() -> Result<T, Error> {
    Err(Error::new(ErrorCode::Unsupported, "a bare platform"))
}

impl Platform for Bare {
    offhand_core::lacks!(capture, apps, displays, open, person_input);

    fn windows(&mut self) -> Result<Vec<Window>, Error> {
        none()
    }
    fn snapshot(&mut self, _: WindowHandle) -> Result<RawElement, Error> {
        none()
    }
    fn focused(&mut self, _: WindowHandle) -> Result<Option<RawElement>, Error> {
        none()
    }
    fn element(&mut self, _: ElementHandle) -> Result<RawElement, Error> {
        none()
    }
    fn act(&mut self, _: ElementHandle, _: &ElementAction) -> Result<(), Error> {
        none()
    }
    fn input(&mut self, _: &InputEvent) -> Result<(), Error> {
        none()
    }
    fn confirm(&mut self, _: &str, _: Duration) -> Result<Answer, Error> {
        none()
    }
    fn presses(&mut self, _: Key) -> Result<Vec<Instant>, Error> {
        none()
    }
}

#[test]
fn a_platform_shows_the_person_nothing_unless_it_says_so() {
    assert!(!Bare.shown_to_person(), "the trait's own answer is no");
    for name in [None, Some("Mail")] {
        assert_eq!(Bare.started(name), None, "it remembers nothing it opened");
    }
    let asked = Bare.show_to_person(&Watch::default());
    assert_eq!(
        asked.map_err(|error| error.code),
        Err(ErrorCode::Unsupported)
    );
    let mut fake = FakePlatform::new();
    assert!(!fake.shown_to_person(), "nobody scripted a watch window");
    fake.set_shown(true);
    // A call that is made to fail is not this one: it only looks.
    fake.fail_next(Error::new(ErrorCode::Io, "the next call fails"));
    assert!(fake.shown_to_person());
    assert_eq!(
        fake.windows().map_err(|error| error.code),
        Err(ErrorCode::Io)
    );
    fake.set_shown(false);
    assert!(!fake.shown_to_person());
}

#[test]
fn what_a_platform_says_it_lacks_is_unsupported_and_named() {
    let window = CaptureTarget::Window(WindowHandle(1));
    let said = |error: Error| (error.code, error.message);
    let lacks = |what: &str| {
        let message = format!("this platform cannot {what}");
        (ErrorCode::Unsupported, message)
    };
    let picture = Bare.capture(window).map(drop).map_err(said);
    assert_eq!(picture, Err(lacks("take a picture of the screen")));
    let apps = Bare.apps().map(drop).map_err(said);
    assert_eq!(apps, Err(lacks("list the running apps")));
    let displays = Bare.displays().map(drop).map_err(said);
    assert_eq!(displays, Err(lacks("list the displays")));
    let start = Bare.person_input(PersonWatch::Start { moves: true });
    assert_eq!(start, Ok(None), "core pauses for nobody");
}
