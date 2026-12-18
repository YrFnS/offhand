//! The apps and displays the fake platform lists.

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Bounds;
use offhand_core::platform::fake::FakePlatform;
use offhand_core::platform::{App, Display, Platform};

fn app(name: &str, pid: u32, windows: usize) -> App {
    App {
        name: name.to_owned(),
        pid,
        windows,
    }
}

fn display(number: u32, x: i32, primary: bool) -> Display {
    Display {
        number,
        bounds: Bounds {
            x,
            y: 0,
            width: 1920,
            height: 1080,
        },
        scale_percent: 100,
        primary,
    }
}

#[test]
fn it_lists_the_scripted_apps_and_displays_through_the_trait() {
    let mut fake = FakePlatform::new();
    let apps = vec![app("editor", 40, 2), app("", 41, 1)];
    let displays = vec![display(1, 0, true), display(2, -1920, false)];
    fake.set_apps(apps.clone());
    fake.set_displays(displays.clone());
    let platform: &mut dyn Platform = &mut fake;
    assert_eq!(platform.apps().unwrap(), apps);
    assert_eq!(platform.displays().unwrap(), displays);

    // A new script takes the place of the one before.
    fake.set_apps(vec![app("mail", 7, 1)]);
    assert_eq!(fake.apps().unwrap(), [app("mail", 7, 1)]);
}

#[test]
fn nothing_scripted_is_nothing_listed() {
    let mut fake = FakePlatform::new();
    assert!(fake.apps().unwrap().is_empty());
    assert!(fake.displays().unwrap().is_empty());
}

#[test]
fn an_injected_failure_fails_a_listing_once() {
    let mut fake = FakePlatform::new();
    fake.set_displays(vec![display(1, 0, true)]);
    fake.fail_next(Error::new(ErrorCode::Io, "no desktop"));
    assert_eq!(fake.apps().unwrap_err().code, ErrorCode::Io);
    fake.fail_next(Error::new(ErrorCode::PermissionMissing, "no access"));
    let error = fake.displays().unwrap_err();
    assert_eq!(error.code, ErrorCode::PermissionMissing);
    assert_eq!(fake.displays().unwrap().len(), 1);
}
