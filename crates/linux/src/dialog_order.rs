//! The order a line of a question is drawn in, left to right, when some of
//! it is written from right to left.
//!
//! The rules are those of the Unicode Bidirectional Algorithm (UAX #9) for
//! text with no embeddings: its W, N, I and L rules by name below. offhand's
//! own words run from left to right and a quotation mark ends a stretch, so
//! what a name holds is ordered inside its own quotation marks and moves
//! nothing outside them. A stretch runs the way its first letter does.
//!
//! The core writes a quotation mark or a backslash inside a name as an
//! escape, `\"` or `\\` (`text::quote_shown`), so one that stands alone is
//! always offhand's own. The characters that ask for another order never get
//! here either: the core or `dialog_text` shows them as escapes. An escape
//! is one thing that is no letter, as UAX #9 has it for an object set in the
//! text (U+FFFC): it follows the words around it, and is itself read from
//! left to right.

use Class::{Arabic, European, Left, Other, Right, Separator, Sign, Terminator};

use crate::dialog_arabic::ours;

const QUOTE: u16 = 0x22;

/// The classes of UAX #9 the units of a question have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    Left,
    /// AL. A mark counts as the letter it is on (W1).
    Right,
    /// EN, a digit.
    European,
    /// AN, an Arabic digit, or a digit after an Arabic letter.
    Arabic,
    /// ES, ET and CS: what may stand in or at a number.
    Sign,
    Terminator,
    Separator,
    Other,
}

fn class(unit: u16) -> Class {
    let ch = char::from_u32(unit.into()).unwrap_or(' ');
    match ch {
        '0'..='9' | '\u{b2}' | '\u{b3}' | '\u{b9}' => European,
        '\u{660}'..='\u{669}' | '\u{66b}' | '\u{66c}' => Arabic,
        '+' | '-' => Sign,
        '#'..='%' | '\u{a2}'..='\u{a5}' | '\u{b0}' | '\u{b1}' | '\u{66a}' => Terminator,
        ',' | '.' | '/' | ':' | '\u{60c}' => Separator,
        _ if ours(unit) => Right,
        _ if ch.is_alphanumeric() && !('\u{bc}'..='\u{be}').contains(&ch) => Left,
        _ => Other,
    }
}

/// A unit, or all those of one escape, and the level it is at: an even one
/// runs from left to right, an odd one from right to left.
pub(crate) type Piece<'a> = (&'a [u16], u8);

/// The pieces of a whole line, before it is cut to fit.
pub(crate) fn pieces(line: &[u16]) -> Vec<Piece<'_>> {
    const OBJECT: u16 = 0xfffc;
    let (mut pieces, mut signs, mut rest) = (Vec::new(), Vec::new(), line);
    while let Some(first) = rest.first() {
        let escaped = escape(rest);
        signs.push(if escaped == 0 { *first } else { OBJECT });
        let (piece, after) = rest.split_at(escaped.max(1));
        pieces.push((piece, 0));
        rest = after;
    }
    let mut levels = Vec::with_capacity(signs.len());
    for stretch in signs.split_inclusive(|sign| *sign == QUOTE) {
        let (inside, quote) = match stretch {
            [inside @ .., QUOTE] => (inside, true),
            _ => (stretch, false),
        };
        levels.extend(within(inside));
        levels.extend(quote.then_some(0));
    }
    for (piece, level) in pieces.iter_mut().zip(levels) {
        piece.1 = level;
    }
    pieces
}

/// How many characters the escape has that `text` starts with, 0 for none:
/// one of those the core writes in a quoted text, or `\u{...}`.
pub(crate) fn escape<T: Copy + Into<u32>>(text: &[T]) -> usize {
    let at = |at: usize| {
        let one = text.get(at).and_then(|one| char::from_u32((*one).into()));
        one.unwrap_or('\0')
    };
    match (at(0), at(1), at(2)) {
        ('\\', '"' | '\\' | 'n' | 'r' | 't', _) => 2,
        ('\\', 'u', '{') => {
            // The most digits a character has.
            let digits = (3..9).take_while(|one| at(*one).is_ascii_hexdigit());
            let end = 3 + digits.count();
            if end > 3 && at(end) == '}' {
                end + 1
            } else {
                0
            }
        }
        _ => 0,
    }
}

fn within(units: &[u16]) -> Vec<u8> {
    let mut classes: Vec<Class> = units.iter().map(|unit| class(*unit)).collect();
    // P2 and P3. A digit of another script is Left here and no letter.
    let letter = |unit: u16| char::from_u32(unit.into()).is_some_and(char::is_alphabetic);
    let mut firsts = classes.iter().zip(units);
    let base = firsts.find(|(class, unit)| **class == Right || **class == Left && letter(**unit));
    let base = base.map_or(Left, |(class, _)| *class);
    numbers(&mut classes, base);
    brackets(units, &mut classes, base);
    // N1 and N2: what is between two sides that run alike runs with them.
    let nearest = |last: &mut Class, class: &Class| {
        *last = side(*class).unwrap_or(*last);
        Some(*last)
    };
    let before: Vec<Class> = classes.iter().scan(base, nearest).collect();
    let mut after: Vec<Class> = classes.iter().rev().scan(base, nearest).collect();
    after.reverse();
    let ways = before.into_iter().zip(after);
    ways.zip(classes)
        .map(|((before, after), class)| {
            let way = if before == after { before } else { base };
            // I1 and I2.
            match class {
                European | Arabic => 2,
                Left | Right | Sign | Terminator | Separator | Other => match (way, base) {
                    (Right, _) => 1,
                    (_, Right) => 2,
                    _ => 0,
                },
            }
        })
        .collect()
}

/// The way a unit runs for its neighbours: a number counts as right to left.
fn side(class: Class) -> Option<Class> {
    match class {
        Left => Some(Left),
        Right | European | Arabic => Some(Right),
        Sign | Terminator | Separator | Other => None,
    }
}

/// W2 to W7: what is a number, and what belongs to one.
fn numbers(classes: &mut [Class], base: Class) {
    let mut last = Other;
    for class in classes.iter_mut() {
        match *class {
            Left | Right => last = *class,
            European if last == Right => *class = Arabic,
            European | Arabic | Sign | Terminator | Separator | Other => {}
        }
    }
    for at in 1..classes.len().saturating_sub(1) {
        let (before, after) = (classes[at - 1], classes[at + 1]);
        let joins = match classes[at] {
            Separator => matches!(before, European | Arabic),
            Sign => before == European,
            Left | Right | European | Arabic | Terminator | Other => false,
        };
        if joins && before == after {
            classes[at] = before;
        }
    }
    for run in classes.chunk_by_mut(|a, b| {
        let number = |class| matches!(class, European | Terminator);
        number(*a) && number(*b)
    }) {
        if run.contains(&European) {
            run.fill(European);
        }
    }
    let mut last = base;
    for class in classes {
        match *class {
            Left | Right => last = *class,
            European if last == Left => *class = Left,
            European | Arabic | Sign | Terminator | Separator | Other => {}
        }
    }
}

const BRACKETS: [(u8, u8); 3] = [(b'(', b')'), (b'[', b']'), (b'{', b'}')];

/// N0: the two brackets of a pair run the same way.
fn brackets(units: &[u16], classes: &mut [Class], base: Class) {
    let (mut open, mut pairs) = (Vec::new(), Vec::new());
    for (at, unit) in units.iter().enumerate() {
        if classes[at] != Other {
            continue;
        }
        if BRACKETS.iter().any(|(from, _)| u16::from(*from) == *unit) {
            open.push(at);
        } else if let Some((from, _)) = BRACKETS.iter().find(|(_, to)| u16::from(*to) == *unit)
            && let Some(found) = open.iter().rposition(|at| units[*at] == u16::from(*from))
        {
            pairs.push((open[found], at));
            open.truncate(found);
        }
    }
    pairs.sort_unstable();
    for (from, to) in pairs {
        let inside: Vec<Class> = classes[from..to].iter().filter_map(|c| side(*c)).collect();
        let Some(other) = inside.first().copied() else {
            continue;
        };
        let before = classes[..from].iter().rev().find_map(|c| side(*c));
        let way = if inside.contains(&base) || before != Some(other) {
            base
        } else {
            other
        };
        (classes[from], classes[to]) = (way, way);
    }
}

/// The units of `pieces`, a line that fits the window, in the order they
/// are drawn in.
pub(crate) fn drawn(pieces: &[Piece]) -> Vec<u16> {
    let mut pieces = pieces.to_vec();
    // L1: the spaces a line ends in stay at its end.
    for piece in pieces
        .iter_mut()
        .rev()
        .take_while(|(units, _)| *units == [0x20])
    {
        piece.1 = 0;
    }
    // L2.
    for least in [2, 1] {
        for run in pieces.chunk_by_mut(|a, b| (a.1 >= least) == (b.1 >= least)) {
            if run[0].1 >= least {
                run.reverse();
            }
        }
    }
    let mut drawn = Vec::new();
    for piece in pieces {
        match piece {
            ([unit], 1) => drawn.push(mirrored(*unit)),
            (units, _) => drawn.extend(units),
        }
    }
    drawn
}

/// L4: a bracket among text from right to left faces the other way.
fn mirrored(unit: u16) -> u16 {
    const PAIRS: [(u16, u16); 5] = [
        (0x28, 0x29),
        (0x5b, 0x5d),
        (0x7b, 0x7d),
        (0x3c, 0x3e),
        (0xab, 0xbb),
    ];
    let found = PAIRS.iter().find_map(|(from, to)| match unit {
        _ if unit == *from => Some(*to),
        _ if unit == *to => Some(*from),
        _ => None,
    });
    found.unwrap_or(unit)
}
