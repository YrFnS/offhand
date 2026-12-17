//! One element of an accessibility snapshot.

/// An element as the safety gate sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    /// The number after `#` in a command.
    pub id: u32,
    /// The accessibility role, such as `button`.
    pub role: String,
    /// The label a person would read.
    pub name: String,
    /// True for a field that hides what is typed.
    pub password: bool,
}
