//! What a paused session answers: why it paused, and what still runs.

use crate::modes::Mode;

/// What a paused session answers. It names no tool: `offhand act` has none
/// to offer, and `offhand mcp` adds its own.
const PAUSED: &str = "input that offhand did not post was seen: the person at the machine used \
                      their own mouse or keyboard, or another program posted input. The session \
                      is paused and runs no line until the person says it may go on";

/// The same of an auto session.
const REAL_INPUT_PAUSED: &str = "input that offhand did not post was seen: the person at the \
                                 machine used their own mouse or keyboard, or another program \
                                 posted input. Until the person says it may go on, the session \
                                 posts no real input, opens and brings forward no window, moves no \
                                 keyboard focus, and does nothing to its window while that is in \
                                 front; any other line still runs";

/// What a session answers that paused because its watch went blind.
const BLIND: &str = "the watch for the person's own mouse and keyboard did not see input that \
                     offhand posted, so it would not see theirs, as while a window of a program \
                     run as administrator is in front. The session is paused and runs no line \
                     until the person says it may go on";

/// The same of an auto session.
const REAL_INPUT_BLIND: &str = "the watch for the person's own mouse and keyboard did not see \
                                input that offhand posted, so it would not see theirs, as while \
                                a window of a program run as administrator is in front. Until \
                                the person says it may go on, the session posts no real input, \
                                opens and brings forward no window, moves no keyboard focus, and \
                                does nothing to its window while that is in front; any other \
                                line still runs";

/// What a session in `mode` answers for what its pause holds back. `blind`:
/// it paused because its watch missed input, and not because it saw any.
pub(super) const fn why(mode: Mode, blind: bool) -> &'static str {
    match (mode, blind) {
        (Mode::Auto, false) => REAL_INPUT_PAUSED,
        (Mode::Auto, true) => REAL_INPUT_BLIND,
        // Only drive mode's is ever said.
        (Mode::DryRun | Mode::Guide | Mode::Background | Mode::Drive, false) => PAUSED,
        (Mode::DryRun | Mode::Guide | Mode::Background | Mode::Drive, true) => BLIND,
    }
}
