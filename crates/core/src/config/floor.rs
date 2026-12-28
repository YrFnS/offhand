//! The floor under the `[safety]` settings. A setting may tune a rule under
//! Safety in `AGENTS.md` and none turns one off, because the agent that
//! offhand serves can edit the config file. Each check here refuses a value
//! that would leave a rule with nothing in it.

use super::Safety;
use crate::actions::{Key, NamedKey};
use crate::error::{Error, ErrorCode};
use crate::safety::RiskRules;
use crate::text::{is_invisible, printable, visible};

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

/// The last function key `safety.stop_key` may be. A key the person does
/// not have stops nothing. Which keys are allowed is a judgement, not a
/// count of keyboards: the letters, the digits, the keys core names and F1
/// to F12 are keys of a full-size keyboard, and a compact or a laptop
/// board puts some of them behind Fn. F13 to F24 are left out.
const STOP_KEY_F_MOST: u8 = 12;

/// The most `safety.stop_presses` may be. At the least time between two
/// presses, `STOP_GAP_MILLIS_LEAST`, five take 800 ms; a sixth would make
/// the fastest stop a config can ask for take a second.
const STOP_PRESSES_MOST: u8 = 5;

/// The least time `safety.stop_millis` must leave for each press of the
/// stop key after the first: a third of the 600 ms the default leaves
/// between its two presses, which is five presses a second. It is a
/// judgement of what a hand does in a hurry, not a measured limit.
const STOP_GAP_MILLIS_LEAST: u32 = 200;

/// The length of the longest reason the gate words, beside the risk word
/// it names twice: a drag whose two ends both carry a risk word, each name
/// cut as the gate cuts it. The test
/// `the_floor_of_the_question_holds_the_longest_reason` in
/// `floor_question_tests` measures those reasons, for names of printable
/// and of escaped characters, and fails when one outgrows this.
const REASON_CHARS: usize = 199;

/// The most `safety.send_minutes` may be: a day's work.
pub const SEND_MINUTES_MOST: u32 = 480;

/// The most `safety.confirm_chars` may be: twice the default. The question
/// shows at most four texts of this length, 30 lines of 80 characters, which
/// with its own words still fit above the buttons on a screen 768 points
/// high. That is reckoned, not run: the window on Windows does not scroll
/// and is not shown for a question that does not fit the display whole, and
/// the window on Linux cuts a longer question and says to answer no.
const CONFIRM_CHARS_MOST: usize = 600;

/// The least `safety.confirm_chars` may be with `rules`: the longest
/// reason their gate words, 221 with the built-in words and 2 more for
/// each character by which a word of the config file is longer.
pub(super) fn confirm_chars_least(rules: &RiskRules) -> usize {
    REASON_CHARS + 2 * rules.longest_word()
}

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
    // The risk rules compare letters and digits that take space, and drop
    // an entry with none: a file would list a word that counts for nothing.
    let worded = |word: &&String| {
        let counts = |c: char| c.is_alphanumeric() && !is_invisible(c);
        word.chars().any(counts)
    };
    if let Some(word) = safety.risk_words.iter().find(|word| !worded(word)) {
        return Err(Error::new(
            ErrorCode::InvalidConfig,
            format!(
                "safety.risk_words names `{}`, which holds no letter and no digit and so \
                 matches no name on a screen; write a word or a phrase, as in \
                 risk_words = [\"archive\"]",
                visible(word)
            ),
        ));
    }
    let chars = confirm_chars_least(rules);
    if chars > CONFIRM_CHARS_MOST {
        let most = (CONFIRM_CHARS_MOST - REASON_CHARS) / 2;
        return Err(Error::new(
            ErrorCode::InvalidConfig,
            format!(
                "safety.risk_words names a word or phrase of {} characters, and the question \
                 to the person has room for {most}; write a shorter one",
                rules.longest_word()
            ),
        ));
    }
    if safety.send_minutes > SEND_MINUTES_MOST {
        return refuse(
            "send_minutes",
            &format!("is {}, longer than a yes may last", safety.send_minutes),
            ASKS,
            &format!("give {SEND_MINUTES_MOST} or less, or 0 to be asked each time"),
        );
    }
    if safety.confirm_chars > CONFIRM_CHARS_MOST {
        return refuse(
            "confirm_chars",
            &format!(
                "is {}, so many characters that the question may not fit on a screen",
                safety.confirm_chars
            ),
            ASKS,
            &format!(
                "give {CONFIRM_CHARS_MOST} or less, as in confirm_chars = {}",
                Safety::default().confirm_chars
            ),
        );
    }
    if safety.confirm_chars < chars {
        return refuse(
            "confirm_chars",
            &format!(
                "is {}, too few characters for the question to show the command and the \
                 reason it is asked",
                safety.confirm_chars
            ),
            ASKS,
            &format!(
                "give {chars} or more, the length of the longest reason with the longest \
                 risk word in it, as in confirm_chars = {}",
                chars.max(Safety::default().confirm_chars)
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
    let common = match safety.watched_key()? {
        Key::Char(c) => c.is_ascii_alphanumeric(),
        Key::Named(NamedKey::F(number)) => number <= STOP_KEY_F_MOST,
        Key::Named(
            NamedKey::Enter
            | NamedKey::Tab
            | NamedKey::Escape
            | NamedKey::Space
            | NamedKey::Backspace
            | NamedKey::Delete
            | NamedKey::Insert
            | NamedKey::Home
            | NamedKey::End
            | NamedKey::PageUp
            | NamedKey::PageDown
            | NamedKey::Up
            | NamedKey::Down
            | NamedKey::Left
            | NamedKey::Right,
        ) => true,
    };
    if !common {
        return refuse(
            "stop_key",
            &format!(
                "`{}` is not one of the keys the stop key may be",
                printable(&safety.stop_key)
            ),
            STOPS,
            &format!(
                "name a letter, a digit, a named key such as esc, tab, space or home, or f1 \
                 to f{STOP_KEY_F_MOST}, as in stop_key = \"esc\""
            ),
        );
    }
    if safety.stop_presses > STOP_PRESSES_MOST {
        return refuse(
            "stop_presses",
            &format!(
                "is {}, more presses than a person makes in a hurry",
                safety.stop_presses
            ),
            STOPS,
            &format!(
                "give 1 to {STOP_PRESSES_MOST}, as in stop_presses = {}",
                Safety::default().stop_presses
            ),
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
