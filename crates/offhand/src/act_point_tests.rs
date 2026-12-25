//! `offhand act` and a line that names a point.

use offhand_core::error::ErrorCode;

use crate::act_tests::{act, observed};
use crate::test_desktop::desktop;

/// A point is a pixel of a picture, and the command line sends none: a
/// real mode runs no line of a batch that names one.
#[test]
fn a_real_mode_takes_no_point() {
    for mode in ["background", "auto", "drive"] {
        let mut platform = desktop();
        let (mark, _) = observed(&mut platform, &[]);
        let options = ["--mode", mode, "--window", "103", "--snapshot", &mark];
        let lines = ["type \"hi\"", "move 10,10"];
        let refused = act(&mut platform, &[&options[..], &lines].concat()).err();
        let refused = refused.expect("the batch does not start");
        assert_eq!(refused.code, ErrorCode::InvalidCommand, "{mode}");
        let said = &refused.message;
        assert!(said.contains("`offhand act` sends none"), "{said}");
        // An option of the MCP tool, which this command does not have.
        assert!(!said.contains("screenshot"), "{said}");
        assert!(platform.received().is_empty(), "{mode}");
    }
}
