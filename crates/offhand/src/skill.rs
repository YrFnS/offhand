//! `offhand skill`: the skill file that teaches an agent to use offhand. It
//! ships in the binary, so it is of the binary that prints it, and
//! `skill_tests` holds the command lines, error codes, tools and options
//! it names to the parsers that take them.

/// `skill/SKILL.md`, byte for byte: Markdown under the YAML front matter of
/// an agent skill. `.gitattributes` gives it the same line endings on every
/// system, so every build prints the same bytes.
pub const SKILL: &str = include_str!("../skill/SKILL.md");
