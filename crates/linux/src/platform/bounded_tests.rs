//! The calls of the platform against an X server and an app that answer
//! each question late, and never fail to: only a time for all of them ends
//! such a call.

use std::collections::HashMap;
use std::thread::sleep;
use std::time::Duration;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{CaptureTarget, Platform};

use super::LinuxPlatform;
use crate::acting_tests::slow;
use crate::bus::Bus;
use crate::bus_tests::{Fake, back};
use crate::handles::Handles;
use crate::lend::Lends;
use crate::local_tests::{Folder, LIMIT, ended, seven};
use crate::x11::Desktop;

fn platform(desktop: Desktop) -> LinuxPlatform {
    LinuxPlatform {
        own: None,
        drawn: None,
        desktop,
        listed: HashMap::new(),
        request: LIMIT,
        next_element: 1,
        handles: Handles::default(),
        watch: None,
        person: None,
        typing_pause: Duration::ZERO,
        apps: Default::default(),
        lends: Lends::settling(Duration::ZERO),
        clipboard: crate::clipboard::LinuxClipboard::new(LIMIT),
    }
}

/// Holds `call` to end soon after the limit for all of its waits.
fn is_bounded(name: &str, call: fn(&mut LinuxPlatform) -> Result<(), Error>) {
    let folder = Folder::new(name);
    slow(&folder.door(), LIMIT / 2, false);
    let mut platform = platform(seven(&folder.door()));
    let (done, took) = ended(move || call(&mut platform));
    let failed = done.expect_err("its answers take longer than that");
    assert_eq!(failed.code, ErrorCode::Io, "{name}: {failed:?}");
    let said = "not all of them within";
    assert!(failed.message.contains(said), "{name}: {}", failed.message);
    assert!(took < LIMIT * 4, "{name}: {took:?}");
}

#[test]
fn a_look_at_the_x_server_has_one_limit_for_all_its_waits() {
    is_bounded("list", |platform| platform.windows().map(drop));
    is_bounded("apps", |platform| platform.apps().map(drop));
    is_bounded("picture", |platform| {
        platform.capture(CaptureTarget::Display(1)).map(drop)
    });
}

#[test]
fn what_is_asked_of_an_app_has_one_limit_for_all_its_answers() {
    let fake = Fake::start("late", |call| {
        sleep(LIMIT / 2);
        back(call, &0_u32)
    });
    let door = fake.door();
    let (done, took) = ended(move || {
        let mut bus = Bus::open(&door, LIMIT)?;
        bus.lasts(LIMIT * 2);
        for _ in 0..50 {
            let call = bus.method(":1.7", "/a", "a.b", "C", &())?;
            bus.answers(&[call])?;
        }
        Ok::<_, Error>(())
    });
    let failed = done.expect_err("fifty answers take far longer");
    assert!(
        failed.message.contains("not all of them within 400 ms"),
        "{failed:?}"
    );
    assert!(took < LIMIT * 5, "{took:?}");
}
