//! What works on this computer, for a person who has just installed offhand:
//! one short line for each thing offhand does. `offhand doctor` says why.

use offhand_core::text::printable;

use super::listing::{DRIVE, PERSON, PICTURES, WINDOWS};
use super::{BEHIND, Report, SCREEN, STOP_KEY, Status};

/// The checks that are about something offhand does, and what that is. The
/// others are said only when they are wrong.
const DOES: [(&str, &str); 7] = [
    (SCREEN, "read what your windows show"),
    (BEHIND, "work in a window that stays behind yours"),
    (WINDOWS, "find your windows by name"),
    (PICTURES, "take a picture of a window"),
    (
        DRIVE,
        "use the real mouse and keyboard, in a mode you choose",
    ),
    (PERSON, "wait when you use your mouse or keyboard"),
    (
        STOP_KEY,
        "stop when you press its stop key (Esc twice, unless you changed it)",
    ),
];

impl Report {
    pub fn plain(&self) -> String {
        let mut text = String::new();
        for check in &self.0 {
            let does = DOES.iter().find(|(name, _)| *name == check.name);
            let says = match (does, check.status) {
                (Some((_, does)), _) => (*does).to_owned(),
                (None, Status::Ok | Status::Unknown) => continue,
                (None, Status::Problem) => printable(&check.says),
            };
            let word = match check.status {
                Status::Ok => "yes",
                Status::Problem if does.is_none() => "problem",
                Status::Problem => "no",
                Status::Unknown => "not sure",
            };
            text += &format!("  {word:<8}  {says}\n");
            // Why, and what to do. Of what waits on another line, that one says it.
            if let (Status::Problem, Some(fix)) = (check.status, check.fix) {
                if does.is_some() {
                    text += &format!("            {}\n", printable(&check.says));
                }
                text += &format!("            {fix}\n");
            }
        }
        text
    }
}
