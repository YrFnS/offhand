//! The floor under the `[safety]` settings. A setting may tune a rule under
//! Safety in `AGENTS.md` and none turns one off, because the agent that
//! offhand serves can edit the config file. Each check here refuses a value
//! that would leave a rule with nothing in it.

use crate::error::{Error, ErrorCode};
use crate::safety::RiskRules;

const ASKS: &str = "sending, deleting and paying wait for a yes from the person at the machine";

/// Fails when a value of `[safety]` turns a rule off. `rules` are the risk
/// rules built from it. An error names the setting, the rule, and a value
/// that is allowed.
pub(super) fn check(rules: &RiskRules) -> Result<(), Error> {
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
    Ok(())
}
