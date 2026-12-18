//! Which call makes the platform of a run on each desktop. Neither call is
//! made here: a run on the agent's own desktop that got the person's
//! platform would act on the person's windows, and one on the person's that
//! got the other would make a desktop nobody asked for.

use std::ptr::fn_addr_eq;

use offhand_core::desktop::Desktop;
use offhand_windows::WindowsPlatform;

use crate::this_os::{Maker, maker};

#[test]
fn each_desktop_gets_the_platform_made_for_it() {
    let persons: Maker = WindowsPlatform::new;
    let own: Maker = WindowsPlatform::on_own_desktop;
    assert!(!fn_addr_eq(persons, own), "the two are one call");
    assert!(fn_addr_eq(maker(Desktop::Own), own), "the agent's own");
    assert!(fn_addr_eq(maker(Desktop::Person), persons), "the person's");
}
