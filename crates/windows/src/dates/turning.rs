//! How a picker is brought to a date so that its app hears of it (`dates`):
//! what is asked of the picker next, by what it answered last.

use std::{mem, result};

use windows::core::Result;

use super::moment::{self, Arrow, MIDNIGHT, Moment, Part, Wanted};
use crate::until_modal::timed_out;

/// How many presses are tried: each of seven parts can be come by twice, and
/// a picker that nothing was selected in, or that has a check box, takes a
/// press more to come to the next.
const TRIES: usize = 20;

/// One thing asked of the picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    /// Hold this, or no date, with no word to the app.
    Hold(Option<Moment>),
    /// Turn the selected part by one, which the app hears.
    Press(Arrow),
    /// Select the next part.
    Next,
}

/// What the picker has after a step: None in one whose box is not ticked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Seen {
    pub moment: Option<Moment>,
    /// The text on it, in its app's language and format.
    pub text: String,
}

/// The first and the last moment that a picker takes.
pub(crate) type Range = (Option<Moment>, Option<Moment>);

/// What a picker is made to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Kind {
    pub range: Range,
    /// It has a check box, which is one more part to select and the selected
    /// one again whenever it is given a date to hold.
    pub boxed: bool,
}

/// The parts in the order they are guessed to be in, the ones that `wanted`
/// names first. Which is selected cannot be asked.
fn guesses(wanted: Wanted) -> Vec<Part> {
    use Part::{Day, Half, Hour, Minute, Month, Second, Year};
    let mut parts = vec![Month, Day, Year, Hour, Minute, Second, Half];
    if wanted.date.is_none() {
        parts.rotate_left(3);
    }
    parts
}

fn same(one: Option<Moment>, other: Moment) -> bool {
    matches!(one, Some(one) if one.is(other))
}

/// The moment to set: `wanted`, and what the picker `holds` for what that
/// leaves out. The day alone is asked for on the first or the last day of the
/// range, so its time is then one that the range has. The error says why there
/// is none.
fn whole(
    wanted: Wanted,
    holds: Option<Moment>,
    (least, most): Range,
) -> result::Result<Moment, String> {
    let date = wanted.date.or(holds.map(|holds| holds.date)).ok_or(
        "it holds no date while its box is not ticked, and a time alone does not say which: \
         give both, as 2027-03-14T07:30; nothing was set",
    )?;
    let time = wanted.time.or(holds.map(|holds| holds.time));
    let mut whole = Moment {
        date,
        time: time.unwrap_or(MIDNIGHT),
    };
    if wanted.time.is_none() {
        let day = |end: &Moment| end.date == date;
        whole = least.filter(day).map_or(whole, |least| whole.max(least));
        whole = most.filter(day).map_or(whole, |most| whole.min(most));
    }
    if least.is_some_and(|least| whole < least) || most.is_some_and(|most| most < whole) {
        let end = |end: Option<Moment>| end.map_or("any".to_owned(), |end| end.to_string());
        return Err(format!(
            "{whole} is outside what this takes, which is {} to {}; nothing was set",
            end(least),
            end(most)
        ));
    }
    Ok(whole)
}

/// Brings a picker of `kind` that has `first` to `wanted`, each step
/// through `take`, which answers what the picker has after it. None once the
/// picker has that and its app heard, and else why not. The picker then holds
/// what its app heard last, and never a date that its app does not know of.
pub(crate) fn turn(
    first: Seen,
    wanted: Wanted,
    kind: Kind,
    mut take: impl FnMut(Step) -> Result<Seen>,
) -> Result<Option<String>> {
    let to = match whole(wanted, first.moment, kind.range) {
        Ok(to) => to,
        Err(why) => return Ok(Some(why)),
    };
    if same(first.moment, to) {
        return Ok(None);
    }
    let (mut heard, mut presses) = (first.moment, false);
    let turned = press_to(to, wanted, kind, &mut heard, |step| {
        presses = matches!(step, Step::Press(_));
        take(step)
    });
    match &turned {
        Ok(None) => return Ok(None),
        // The app takes a key all the same that is waited for no more, and
        // hears of what it makes of the date.
        Err(error) if presses && timed_out(error) => return turned,
        Ok(Some(_)) | Err(_) => {}
    }
    let back = take(Step::Hold(heard));
    let why = turned?;
    let left = back?.moment;
    Ok(why.map(|why| {
        if left == first.moment {
            format!("{why}; nothing was set")
        } else {
            format!("{why}; it now holds {}", moment::told(left))
        }
    }))
}

/// Whether the picker shows what `wanted` names, by whether its text is
/// another one for others: it may show a date alone, or a time alone.
/// `shown` is what it has with `to` in it.
fn hidden(
    to: Moment,
    wanted: Wanted,
    shown: &Seen,
    take: &mut impl FnMut(Step) -> Result<Seen>,
) -> Result<Option<&'static str>> {
    let mut same_text = |others: &[Moment]| -> Result<bool> {
        for other in others {
            let seen = take(Step::Hold(Some(*other)))?;
            // One outside the range is not taken, and says nothing.
            if same(seen.moment, *other) {
                return Ok(seen.text == shown.text);
            }
        }
        Ok(false)
    };
    if wanted.date.is_some() && same_text(&to.other_dates())? {
        return Ok(Some("it shows no date, so give it a time alone, as 07:30"));
    }
    if wanted.time.is_some() && same_text(&[to.other_time()])? {
        return Ok(Some(
            "it shows no time, so give it a date alone, as 2027-03-14",
        ));
    }
    Ok(None)
}

/// Has the picker hold what one press on `part` turns into `to`, and says
/// which press. None when the range ends on either side of `to`, or `part`
/// has no such step.
fn one_off(
    to: Moment,
    part: Part,
    take: &mut impl FnMut(Step) -> Result<Seen>,
) -> Result<Option<(Moment, Arrow)>> {
    for (before, arrow) in to.steps_to(part) {
        if same(take(Step::Hold(Some(before)))?.moment, before) {
            return Ok(Some((before, arrow)));
        }
    }
    Ok(None)
}

/// `turn` for a moment that is not the one it has. `heard` is what the app
/// knows of.
fn press_to(
    to: Moment,
    wanted: Wanted,
    Kind { range, boxed }: Kind,
    heard: &mut Option<Moment>,
    mut take: impl FnMut(Step) -> Result<Seen>,
) -> Result<Option<String>> {
    let shown = take(Step::Hold(Some(to)))?;
    if !same(shown.moment, to) {
        return Ok(Some(format!("the picker does not take {to}")));
    }
    // One without a date has to be given both, whatever it shows.
    if heard.is_some()
        && let Some(why) = hidden(to, wanted, &shown, &mut take)?
    {
        return Ok(Some(why.to_owned()));
    }
    let order = guesses(wanted);
    let mut ways = order.clone();
    ways.retain(|part| to.steps_to(*part).next().is_some());
    let after = |part: Part, ways: &[Part]| {
        let from = order.iter().cycle().skip_while(|next| **next != part);
        let mut next = from.skip(1).take(order.len());
        next.find(|next| ways.contains(next)).copied()
    };
    // Whether the next part is to be selected, and how many are gone on by
    // in a picker that starts from its check box again.
    let (mut goes_on, mut on) = (false, usize::from(boxed));
    // The part taken for the selected one, and whether a press showed it to be.
    let (mut guess, mut sure) = (ways.first().copied(), false);
    for _ in 0..TRIES {
        let Some(part) = guess else {
            break;
        };
        if mem::take(&mut goes_on) {
            if boxed {
                on += 1;
            } else {
                take(Step::Next)?;
            }
        }
        let Some((before, arrow)) = one_off(to, part, &mut take)? else {
            ways.retain(|way| *way != part);
            guess = after(part, &ways);
            goes_on = sure;
            sure = false;
            continue;
        };
        for _ in 0..on {
            take(Step::Next)?;
        }
        let now = take(Step::Press(arrow))?.moment;
        if same(now, before) {
            // Nothing is selected yet.
            goes_on = true;
            sure = false;
            continue;
        }
        *heard = now;
        if same(now, to) {
            return Ok(None);
        }
        if !sure && [range.0, range.1].contains(&now) {
            // Another part went out of the range, and stopped at its end.
            goes_on = true;
            continue;
        }
        // What no key makes of the part that is selected is the app's doing.
        let turned = now.and_then(|now| now.part_since(before));
        let Some(turned) = turned.filter(|turned| !sure && *turned != part) else {
            return Ok(Some("its app does not keep that date".to_owned()));
        };
        sure = ways.contains(&turned);
        goes_on = !sure;
        guess = if sure {
            Some(turned)
        } else {
            after(turned, &ways)
        };
    }
    Ok(Some(
        "no arrow key brings the picker to that date".to_owned(),
    ))
}
