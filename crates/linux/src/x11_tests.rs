use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::time::Duration;

use offhand_core::error::{Error, ErrorCode};

use crate::x11::{Desktop, NoDisplay};

fn absent(display: Option<&str>, wayland: bool) -> NoDisplay {
    match Desktop::connect_to(display, wayland, Duration::from_secs(1)) {
        Ok(_) => panic!("an X server answers at {display:?}"),
        Err(absent) => absent,
    }
}

#[test]
fn no_display_named_is_a_wayland_session_or_none() {
    assert_eq!(absent(None, false), NoDisplay::NoSession);
    assert_eq!(absent(Some(""), false), NoDisplay::NoSession);
    assert_eq!(absent(None, true), NoDisplay::WaylandOnly);
    assert_eq!(absent(Some(""), true), NoDisplay::WaylandOnly);
}

/// `DISPLAY` holds bytes, and ones that are no text were once read as no
/// `DISPLAY` at all.
#[test]
fn a_display_that_is_not_text_is_set_and_refused() {
    let named = OsStr::from_bytes(b":\xff");
    let Err(absent) = Desktop::connect_as(Some(named), true, Duration::from_secs(1)) else {
        panic!("bytes that are no text name a display");
    };
    let error = "it is set, and is not text offhand can read (not valid UTF-8)".to_owned();
    let display = ":\u{fffd}".to_owned();
    assert_eq!(absent, NoDisplay::Refused { display, error });
    let error = Error::from(absent);
    assert_eq!(error.code, ErrorCode::Io);
    assert!(!error.message.contains("not set"), "{}", error.message);

    // Text and no `DISPLAY` are read as before.
    let text = Desktop::connect_as(Some(OsStr::new("")), false, Duration::from_secs(1));
    assert_eq!(text.err(), Some(NoDisplay::NoSession));
    let none = Desktop::connect_as(None, true, Duration::from_secs(1));
    assert_eq!(none.err(), Some(NoDisplay::WaylandOnly));
}

#[test]
fn a_display_no_server_answers_at_is_refused() {
    // No server has a display number this high, so no socket is there; and
    // plain words are no display.
    for display in [":59535", ":59536", "no display"] {
        let NoDisplay::Refused {
            display: named,
            error,
        } = absent(Some(display), true)
        else {
            panic!("{display} is refused");
        };
        assert_eq!(named, display);
        assert!(!error.is_empty(), "{display}");
    }
}

#[test]
fn each_absence_is_an_error_with_a_stable_code() {
    let refused = NoDisplay::Refused {
        display: ":7".to_owned(),
        error: "no such file".to_owned(),
    };
    let error = Error::from(refused);
    assert_eq!(error.code, ErrorCode::Io);
    assert!(error.message.contains("DISPLAY=:7") && error.message.contains("no such file"));

    let not_local = NoDisplay::NotLocal {
        display: "example.com:0".to_owned(),
    };
    let error = Error::from(not_local);
    assert_eq!(error.code, ErrorCode::Unsupported);
    assert_eq!(
        error.message,
        "offhand uses local displays only, and DISPLAY=example.com:0 names a host; it opens no \
         network connection"
    );

    let error = Error::from(NoDisplay::WaylandOnly);
    assert_eq!(error.code, ErrorCode::Unsupported);
    assert!(error.message.contains("Wayland") && error.message.contains("X11"));

    // The code an OS with no platform answers with, and what is missing here.
    let error = Error::from(NoDisplay::NoSession);
    assert_eq!(error.code, ErrorCode::Unsupported);
    assert_eq!(
        error.message,
        "no X11 display was found: DISPLAY is not set; run offhand inside an X11 desktop session"
    );
}
