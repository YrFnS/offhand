//! Making untrusted text safe to show a person, and folding case away to
//! compare two names.

/// True for a character that can rewrite or reorder a line: a control
/// character, a Unicode line or paragraph break, or a bidirectional-text
/// control.
pub fn is_unprintable(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{061c}'
                | '\u{200e}'
                | '\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2066}'..='\u{2069}'
        )
}

/// True for a character that takes no space and so can hide inside a word:
/// Unicode's default-ignorable characters, the interlinear annotation marks
/// and the hieroglyph format controls.
pub fn is_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{00ad}'
            | '\u{034f}'
            | '\u{061c}'
            | '\u{115f}'..='\u{1160}'
            | '\u{17b4}'..='\u{17b5}'
            | '\u{180b}'..='\u{180f}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{3164}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}'
            | '\u{ffa0}'
            | '\u{fff0}'..='\u{fffb}'
            | '\u{13430}'..='\u{1343f}'
            | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0000}'..='\u{e0fff}'
    )
}

/// The `\u{hex}` escape for `c`, which the command lexer reads back.
pub fn escape(c: char) -> String {
    format!("\\u{{{:x}}}", u32::from(c))
}

/// `text` with every unprintable character written as its escape.
pub fn printable(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    for c in text.chars() {
        if is_unprintable(c) {
            shown.push_str(&escape(c));
        } else {
            shown.push(c);
        }
    }
    shown
}

/// `text` as the question to the person at the machine writes it: every
/// character that could end its line, reorder it or hide inside it as its
/// escape. Text written so comes through a second time unchanged, so what
/// is counted in it is what the person is shown.
pub fn visible(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    for c in text.chars() {
        if is_unprintable(c) || is_invisible(c) {
            shown.push_str(&escape(c));
        } else {
            shown.push(c);
        }
    }
    shown
}

/// `text` with case folded away, as `--app`, `--title`, `--text` and the
/// keys of `run.app_notes` are compared. Upper case first, so that a letter
/// whose capital is two letters matches them: "Straße" and "STRASSE" fold
/// alike.
pub fn fold(text: &str) -> String {
    text.to_uppercase().to_lowercase()
}

/// The label `text` without the mark of its access key: "S&end" is shown as
/// "Send". `&&` is how a label writes one `&`, and one before a space is
/// no mark.
pub fn unmarked(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let marked = chars.next_if(|next| c == '&' && !next.is_whitespace());
        shown.push(marked.unwrap_or(c));
    }
    shown
}

/// `text` cut to `max_chars` characters, with a mark when it was longer.
pub fn shorten(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

/// `text` cut to `max_chars` and put in quotes, with every character that
/// could end the quote, end the line or hide written as an escape the
/// command lexer reads.
pub fn quote(text: &str, max_chars: usize) -> String {
    quote_shown(&shorten(text, max_chars), usize::MAX)
}

/// `text` as `quote` writes it, but cut so that no more than `max_shown`
/// characters stand between the quotes, escapes counted at full length and
/// never cut in two. So text written to be long in escapes is no longer
/// than any other.
pub fn quote_shown(text: &str, max_shown: usize) -> String {
    let mut quoted = String::from('"');
    let mut left = max_shown;
    for c in text.chars() {
        let piece = match c {
            '"' => "\\\"".to_owned(),
            '\\' => "\\\\".to_owned(),
            '\n' => "\\n".to_owned(),
            '\r' => "\\r".to_owned(),
            '\t' => "\\t".to_owned(),
            other if is_unprintable(other) || is_invisible(other) => escape(other),
            other => other.to_string(),
        };
        let Some(rest) = left.checked_sub(piece.chars().count()) else {
            quoted.push('…');
            break;
        };
        left = rest;
        quoted.push_str(&piece);
    }
    quoted.push('"');
    quoted
}
