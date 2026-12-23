//! The order a line of a question is drawn in, left to right, when some of
//! it is written from right to left.
//!
//! The rules are those of the Unicode Bidirectional Algorithm (UAX #9) for
//! text with no embeddings: its W, N, I and L rules by name below. offhand's
//! own words run from left to right and a quotation mark ends a stretch, so
//! what a name holds is ordered inside its own quotation marks and moves
//! nothing outside them. A stretch runs the way its first letter does. The
//! characters that ask for another order never get here: `dialog_text`
//! shows them as escapes, and an escape is one word from left to right.
//!
//! shortcut: a quotation mark inside a name ends a stretch too, so the
//! parts of such a name follow each other from left to right, and text that
//! stands in no quotation marks, as the words of a `confirm` line do, runs
//! as offhand's own beside it. To do better, the question must come here
//! with its names marked, not as one text.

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

/// The level of each unit of a whole line, before it is cut to fit: an
/// even one runs from left to right, an odd one from right to left.
pub(crate) fn levels(line: &[u16]) -> Vec<u8> {
    let mut levels = Vec::with_capacity(line.len());
    for stretch in line.split_inclusive(|unit| *unit == QUOTE) {
        let (inside, quote) = match stretch {
            [inside @ .., QUOTE] => (inside, true),
            _ => (stretch, false),
        };
        levels.extend(within(inside));
        levels.extend(quote.then_some(0));
    }
    levels
}

fn within(units: &[u16]) -> Vec<u8> {
    let mut classes: Vec<Class> = units.iter().map(|unit| class(*unit)).collect();
    let (mut base, mut at) = (None, 0);
    while at < units.len() {
        let escaped = escape(&units[at..]);
        classes[at..at + escaped].fill(Left);
        // An escape is no letter: an icon or a mark of direction before an
        // Arabic name does not make it run from left to right.
        let letter = char::from_u32(units[at].into()).is_some_and(char::is_alphabetic);
        if escaped == 0 && (classes[at] == Right || classes[at] == Left && letter) {
            base = base.or(Some(classes[at]));
        }
        at += escaped.max(1);
    }
    let base = base.unwrap_or(Left);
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

/// How many units the escape that `units` starts with has, 0 for none. The
/// core writes an escape of its own for what hides or reorders, and its
/// backslash is an escape here: `\u{5c}u{202e}` is one.
fn escape(units: &[u16]) -> usize {
    const START: [u16; 2] = [b'u' as u16, b'{' as u16];
    const BACKSLASH: u16 = b'\\' as u16;
    let digit =
        |unit: &&u16| char::from_u32((**unit).into()).is_some_and(|c| c.is_ascii_hexdigit());
    let code = |units: &[u16]| {
        let rest = units.strip_prefix(&START)?;
        let digits = rest.iter().take_while(digit).count();
        (rest.get(digits) == Some(&u16::from(b'}'))).then_some(digits + 3)
    };
    let Some(first) = units.strip_prefix(&[BACKSLASH]).and_then(code) else {
        return 0;
    };
    let (own, rest) = units.split_at(first + 1);
    let backslash = own.iter().copied().eq("\\u{5c}".encode_utf16());
    own.len()
        + if backslash {
            code(rest).unwrap_or(0)
        } else {
            0
        }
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

/// A line of `units` that fits the window, in the order it is drawn in,
/// from its `levels`.
pub(crate) fn drawn(units: &[u16], levels: &[u8]) -> Vec<u16> {
    let mut cells: Vec<(u16, u8)> = units.iter().copied().zip(levels.iter().copied()).collect();
    // L1: the spaces a line ends in stay at its end.
    for cell in cells.iter_mut().rev().take_while(|cell| cell.0 == 0x20) {
        cell.1 = 0;
    }
    // L2.
    for least in [2, 1] {
        for run in cells.chunk_by_mut(|a, b| (a.1 >= least) == (b.1 >= least)) {
            if run[0].1 >= least {
                run.reverse();
            }
        }
    }
    cells
        .into_iter()
        .map(|(unit, level)| if level == 1 { mirrored(unit) } else { unit })
        .collect()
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
