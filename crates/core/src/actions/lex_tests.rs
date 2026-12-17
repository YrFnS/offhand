use super::lex::{Token, lex};
use crate::error::ErrorCode;

fn word(text: &str) -> Token {
    Token::Word(text.to_owned())
}

fn quoted(text: &str) -> Token {
    Token::Quoted(text.to_owned())
}

#[test]
fn splits_words_on_any_whitespace() {
    assert_eq!(
        lex("  click \t #12  double ").unwrap(),
        [word("click"), word("#12"), word("double")]
    );
}

#[test]
fn keeps_spaces_inside_quotes() {
    assert_eq!(
        lex(r#"type "hello  world""#).unwrap(),
        [word("type"), quoted("hello  world")]
    );
}

#[test]
fn reads_escapes() {
    assert_eq!(lex(r#""a\n\t\"\\b""#).unwrap(), [quoted("a\n\t\"\\b")]);
}

#[test]
fn empty_line_has_no_tokens() {
    assert_eq!(lex("   ").unwrap(), []);
}

#[test]
fn rejects_unterminated_string() {
    assert_eq!(
        lex(r#"type "abc"#).unwrap_err().code,
        ErrorCode::InvalidCommand
    );
    assert_eq!(
        lex(r#"type "abc\"#).unwrap_err().code,
        ErrorCode::InvalidCommand
    );
}

#[test]
fn rejects_unknown_escape() {
    let error = lex(r#"type "a\qb""#).unwrap_err();
    assert_eq!(error.message, r"unknown escape `\q`");
}
