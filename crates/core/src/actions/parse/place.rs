//! What a line that draws reads beside its word: the place of its shape, and
//! a text where one comes.

use super::{Args, number};
use crate::actions::lex::Token;
use crate::actions::shape::Place;
use crate::error::Error;

impl Args {
    /// A text in quotes, where one comes next.
    pub(in crate::actions) fn optional_text(&mut self) -> Result<Option<String>, Error> {
        match self.tokens.peek() {
            Some(Token::Quoted(_)) => self.filled("the text of the shape").map(Some),
            Some(Token::Word(_)) | None => Ok(None),
        }
    }

    /// Whether a pixel such as `640,400` comes next.
    fn pixel_next(&mut self) -> bool {
        matches!(self.tokens.peek(), Some(Token::Word(word)) if word.contains(','))
    }

    fn pixel(&mut self) -> Result<(u32, u32), Error> {
        let word = self.word("a pixel such as `640,400`")?;
        let (x, y) = word.split_once(',').unwrap_or((&word, ""));
        Ok((number(x)?, number(y)?))
    }

    /// Where a shape goes: an element, a pixel, or two pixels that are
    /// corners of an area.
    pub(in crate::actions) fn place(&mut self) -> Result<Place, Error> {
        if !self.pixel_next() {
            return self.element().map(Place::Element);
        }
        // No name stands for a pixel.
        self.names.push(None);
        let (x, y) = self.pixel()?;
        if self.pixel_next() {
            return Ok(Place::Area((x, y), self.pixel()?));
        }
        Ok(Place::Point(x, y))
    }
}
