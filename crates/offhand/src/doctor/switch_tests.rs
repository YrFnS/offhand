//! The lines of `offhand doctor` on Linux where the session's switch for
//! accessibility is off: a note and no problem, the owner's choice of
//! 2026-12-28.

use super::listing_tests::{reading, report, unread};
use crate::test_desktop::printed_as;

#[test]
fn the_switch_off_is_a_note_that_ends_with_zero_and_claims_no_reading() {
    let report = report(&reading(Ok(false)));
    let data = report.to_json();
    assert_eq!((report.problems(), &data["unknown"]), (0, &2.into()));
    let (screen, behind) = (&data["checks"][2], &data["checks"][3]);
    assert_eq!(
        (&screen["status"], &behind["status"]),
        (&"unknown".into(), &"unknown".into())
    );
    let says = screen["message"].as_str().unwrap();
    assert!(
        says.contains("some apps let offhand read them") && says.contains("some do not"),
        "{says}"
    );
    // offhand writes no desktop setting: the person switches it on.
    let fix = screen["fix"].as_str().unwrap();
    assert!(
        fix.contains("yourself") && fix.contains("IsEnabled b true"),
        "{fix}"
    );
    assert!(!behind["fix"].as_str().unwrap().contains("Fix the"));
    // The first start says neither that reading works nor that it does not.
    assert!(
        report
            .plain()
            .starts_with("  not sure  read what your windows show\n")
    );
    let (json, code) = printed_as("doctor", data, report.problems() == 0);
    assert!(code == 0 && json.contains("\"ok\": true"), "{json}");
}

#[test]
fn every_other_state_of_the_bus_is_still_a_problem() {
    for found_of_the_bus in [
        unread(false, true, "gone"),
        unread(true, false, ""),
        unread(true, true, "late"),
    ] {
        assert_eq!(report(&reading(found_of_the_bus)).problems(), 1);
    }
}
