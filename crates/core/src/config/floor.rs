//! The floor under the `[safety]` settings. A setting may tune a rule under
//! Safety in `AGENTS.md` and none turns one off, because the agent that
//! offhand serves can edit the config file. Each check here refuses a value
//! that would leave a rule with nothing in it.

use super::Safety;
use crate::error::{Error, ErrorCode};
use crate::safety::RiskRules;
use crate::text::printable;

/// The most `safety.stop_settle_millis` and `safety.stop_pace_millis` may
/// be. For the pace, a key offhand pressed stays down and nothing looks at
/// the stop key; for the settle time, a press of the person's can pass for
/// one of offhand's own. A second is a hundred looks of a watch that looks
/// every 10 ms, as the one on Windows does: an own press it has not
/// reported by then, it never will.
const STOP_OWN_MILLIS_MOST: u32 = 1000;

/// The least `safety.stop_pace_millis` may be: twice the 10 ms between two
/// looks of the watch on Windows, `EVERY` in that crate, which core cannot
/// name. A key offhand presses is then down at one look and up at another,
/// even when a look comes late; a press the watch misses hides one of the
/// person's.
const STOP_PACE_MILLIS_LEAST: u32 = 20;

/// The least time `safety.stop_millis` must leave for each press of the
/// stop key after the first: the shortest double-click time the mouse
/// settings of Windows offer, which is as fast as an OS asks a hand to be.
const STOP_GAP_MILLIS_LEAST: u32 = 200;

/// The least `safety.confirm_chars` may be: the longest reason the gate
/// words today, for a drag whose two ends both carry a risk word, with each
/// label cut as the gate cuts it and the longest default risk word. The
/// test `the_floor_of_the_question_holds_the_longest_reason` in
/// `floor_tests` measures that reason and fails when one outgrows this.
pub(super) const CONFIRM_CHARS_LEAST: usize = 221;

const ASKS: &str = "sending, deleting and paying wait for a yes from the person at the machine";
const STOPS: &str = "the stop key stops everything";

/// Fails when a value of `safety` turns a rule off. `rules` are the risk
/// rules built from it. An error names the setting, the rule, and a value
/// that is allowed.
pub(super) fn check(safety: &Safety, rules: &RiskRules) -> Result<(), Error> {
    let refuse = |key: &str, is: &str, rule: &str, valid: &str| {
        Err(Error::new(
            ErrorCode::InvalidConfig,
            format!("safety.{key} {is}, and no setting switches off the rule that {rule}; {valid}"),
        ))
    };
    if !rules.has_words() {
        return refuse(
            "risk_words",
            "names no word",
            ASKS,
            "name at least one word or phrase, as in risk_words = [\"send\", \"delete\"], or \
             leave the key out for the defaults",
        );
    }
    if !rules.has_keys() {
        return refuse(
            "risk_keys",
            "names no shortcut",
            ASKS,
            "name at least one shortcut, as in risk_keys = [\"alt+f4\", \"ctrl+enter\"], or \
             leave the key out for the defaults",
        );
    }
    if safety.confirm_chars < CONFIRM_CHARS_LEAST {
        return refuse(
            "confirm_chars",
            &format!(
                "is {}, too few characters for the question to show the command and the \
                 reason it is asked",
                safety.confirm_chars
            ),
            ASKS,
            &format!(
                "give {CONFIRM_CHARS_LEAST} or more, as in confirm_chars = {}",
                Safety::default().confirm_chars
            ),
        );
    }
    let drive =
        |scheme: &&String| matches!(scheme.as_bytes(), [letter] if letter.is_ascii_alphabetic());
    if let Some(letter) = rules.schemes().iter().find(drive) {
        return refuse(
            "open_schemes",
            &format!(
                "names `{letter}`, a one-letter name that is a drive letter on Windows, so a \
                 path on that drive would open unasked"
            ),
            "`open` asks before it opens a path",
            "name schemes of two letters or more, as in open_schemes = [\"http\", \"https\"]",
        );
    }
    // The shape `OpenTarget::of` takes for the scheme of an address. The
    // gate compares an entry with the text before the first colon, so any
    // other entry can only match text that is no address.
    let shaped = |scheme: &&String| {
        let rest = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.');
        scheme.starts_with(|c: char| c.is_ascii_alphabetic()) && scheme.chars().all(rest)
    };
    if let Some(entry) = rules.schemes().iter().find(|scheme| !shaped(scheme)) {
        return refuse(
            "open_schemes",
            &format!(
                "names `{}`, which is not a scheme, so text that is a path could pass for an \
                 address and open unasked",
                printable(entry)
            ),
            "`open` asks before it opens a path",
            "a scheme is a letter followed by letters, digits, `+`, `-` or `.`, as in \
             open_schemes = [\"http\", \"https\"]",
        );
    }
    // A `u8` of presses: the product fits.
    let gaps = u32::from(safety.stop_presses).saturating_sub(1);
    let least = gaps * STOP_GAP_MILLIS_LEAST;
    if safety.stop_millis < least {
        return refuse(
            "stop_millis",
            &format!(
                "leaves {} ms for {} presses of the stop key, faster than a hand presses",
                safety.stop_millis, safety.stop_presses
            ),
            STOPS,
            &format!(
                "give at least {least}, which is {STOP_GAP_MILLIS_LEAST} for each press after \
                 the first, or ask for fewer presses in safety.stop_presses"
            ),
        );
    }
    let defaults = Safety::default();
    for (key, millis, default) in [
        (
            "stop_settle_millis",
            safety.stop_settle_millis,
            defaults.stop_settle_millis,
        ),
        (
            "stop_pace_millis",
            safety.stop_pace_millis,
            defaults.stop_pace_millis,
        ),
    ] {
        if millis > STOP_OWN_MILLIS_MOST {
            return refuse(
                key,
                &format!("is {millis}"),
                STOPS,
                &format!("give {STOP_OWN_MILLIS_MOST} or less, as in {key} = {default}"),
            );
        }
    }
    if safety.stop_pace_millis < STOP_PACE_MILLIS_LEAST {
        return refuse(
            "stop_pace_millis",
            &format!("is {}", safety.stop_pace_millis),
            STOPS,
            &format!(
                "give {STOP_PACE_MILLIS_LEAST} or more, as in stop_pace_millis = {}",
                defaults.stop_pace_millis
            ),
        );
    }
    Ok(())
}
