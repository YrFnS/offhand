//! The line of `offhand doctor` on Linux that is about a desktop of the
//! agent's own.

use crate::doctor::listing_tests::found;
use crate::doctor::{ConfigFact, DisplayServer, Report};

#[test]
fn a_desktop_of_the_agents_own_that_cannot_be_made_is_no_problem() {
    let says = |own_desktop: Result<(), String>| {
        let display = DisplayServer {
            own_desktop,
            ..found(Some((":0", Ok(()))), false)
        };
        let report = Report::of_linux(&ConfigFact::Defaults, &display, "escape");
        let text = report.to_text();
        let line = text
            .lines()
            .find(|line| line.contains("the agent's own desktop"));
        (line.unwrap_or_default().to_owned(), report.problems())
    };
    let (line, problems) = says(Ok(()));
    assert!(
        line.starts_with("ok       the agent's own desktop: "),
        "{line}"
    );
    let missing = "no program `Xvfb` is in a folder of PATH";
    let (line, others) = says(Err(missing.to_owned()));
    assert_eq!(line, format!("unknown  the agent's own desktop: {missing}"));
    assert_eq!(others, problems);
}
