//! What an agent draws while it works, at a pixel, over an area and at no
//! place of a window: where it goes, how much of it there may be, and that it
//! goes by itself.

use std::time::{Duration, Instant};

use crate::config::{Corner, Marks};
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::perception::Bounds;
use crate::platform::fake::FakePlatform;
use crate::platform::{At, Drawing, frame};
use crate::session::fixtures::{batch, fake, session, stop_code, window};
use crate::session::point_fixtures::picture;
use crate::session::{BatchResult, Session};

const ACTING: [Mode; 3] = [Mode::Background, Mode::Auto, Mode::Drive];

fn open() -> FakePlatform {
    let mut fake = fake();
    fake.set_covers(&[]);
    fake
}

/// Reads the window, with a picture of it, and runs `lines`.
fn go(session: &mut Session, fake: &mut FakePlatform, lines: &str) -> BatchResult {
    let (number, _) = session.observe(fake).expect("the window is read");
    session.pictured(picture(1200, 600));
    let ran = session.run(fake, number, &batch(lines));
    ran.expect("the batch runs")
}

fn last(fake: &mut FakePlatform) -> Drawing {
    let drawn = fake.person().drawn();
    drawn.last().expect("a drawing").clone()
}

#[test]
fn a_mode_that_acts_draws_what_goes_by_itself_and_acts_on_nothing() {
    for mode in ACTING {
        let mut fake = open();
        let lines = "circle #2 \"Save it\"\nsay \"Saving the file\" green";
        let ran = go(&mut session(mode), &mut fake, lines);
        assert_eq!((ran.done, ran.stopped, ran.began), (2, None, false));
        assert!(fake.received().is_empty() && fake.asked().is_empty());
        let drawing = last(&mut fake);
        assert!(drawing.forms.is_empty() && drawing.labels.is_empty());
        let brief = drawing.brief.expect("it goes by itself");
        assert_eq!((brief.forms.len(), brief.labels.len()), (1, 2), "{mode:?}");
        let most = Duration::from_secs(30);
        assert!(brief.stays <= most && brief.stays > most / 2, "{mode:?}");
        let said = &brief.labels[1];
        assert_eq!(said.text, "agent: Saving the file");
        assert_eq!(said.at, At::Corner(Corner::BottomLeft));
        assert_eq!(brief.labels[0].text, "agent: Save it");
    }
}

#[test]
fn guide_mode_keeps_what_it_draws_until_it_is_cleared() {
    let mut fake = open();
    let mut guide = session(Mode::Guide);
    go(&mut guide, &mut fake, "say \"Press the blue button\"");
    let drawing = last(&mut fake);
    assert_eq!((drawing.brief, drawing.labels.len()), (None, 1));
}

#[test]
fn a_shape_goes_at_a_pixel_and_over_an_area_of_the_picture() {
    let mut fake = open();
    let mut guide = session(Mode::Guide);
    // The picture has a pixel to each point of the window, which begins 400
    // points left of the screen.
    let ran = go(&mut guide, &mut fake, "box 100,200 400,350\ncircle 640,400");
    assert_eq!((ran.done, ran.stopped), (2, None));
    let drawing = last(&mut fake);
    let area = Bounds {
        x: -300,
        y: 200,
        width: 301,
        height: 151,
    };
    assert_eq!(drawing.forms[0].parts, frame(area));
    let ring = &drawing.forms[1].parts;
    let holds = |x, y| ring.iter().any(|part| part.holds(x, y));
    assert!(!holds(240, 400), "the pixel itself shows");
    assert!((240..300).any(|x| holds(x, 400)), "{ring:?}");
}

#[test]
fn a_pixel_needs_a_picture_that_has_it_and_a_window_that_shows() {
    for (lines, pictured, covered, code) in [
        ("circle 640,400", false, false, ErrorCode::StaleRef),
        ("circle 1200,10", true, false, ErrorCode::InvalidCommand),
        ("box 10,10 20,600", true, false, ErrorCode::InvalidCommand),
        ("note 640,400 \"Here\"", true, true, ErrorCode::Refused),
    ] {
        let mut fake = open();
        if covered {
            fake.set_covers(&[window().bounds]);
        }
        let mut guide = session(Mode::Guide);
        let (number, _) = guide.observe(&mut fake).expect("the window is read");
        if pictured {
            guide.pictured(picture(1200, 600));
        }
        let ran = guide.run(&mut fake, number, &batch(lines));
        let ran = ran.expect("the batch runs");
        assert_eq!(stop_code(&ran), Some(code), "{lines}");
        assert!(fake.person().drawn().is_empty(), "{lines}");
    }
}

#[test]
fn one_text_is_said_at_a_time() {
    let mut fake = open();
    let mut guide = session(Mode::Guide);
    go(
        &mut guide,
        &mut fake,
        "say \"one\"\nnote #2 \"two\"\nsay \"three\" blue",
    );
    let labels = last(&mut fake).labels;
    let texts: Vec<&str> = labels.iter().map(|label| label.text.as_str()).collect();
    assert_eq!(texts, ["agent: two", "agent: three"]);
    go(&mut guide, &mut fake, "clear");
    assert!(last(&mut fake).is_empty());
}

#[test]
fn on_the_agents_own_desktop_a_text_is_said_and_no_shape_is_drawn() {
    let own = || {
        let own = session(Mode::Background).on_desktop(Desktop::Own);
        own.expect("a session there")
    };
    let mut fake = open();
    let ran = go(&mut own(), &mut fake, "say \"Filling in the form\"");
    assert_eq!((ran.done, ran.stopped), (1, None));
    let brief = last(&mut fake).brief.expect("it goes by itself");
    assert_eq!(brief.labels[0].text, "agent: Filling in the form");
    for line in ["circle #2", "box 10,10 90,90", "note 640,400 \"Here\""] {
        let mut fake = open();
        let ran = go(&mut own(), &mut fake, line);
        assert_eq!(stop_code(&ran), Some(ErrorCode::Refused), "{line}");
        let why = ran.stopped.expect("a stop").error.message;
        assert!(why.contains("the agent's own"), "{why}");
        assert!(fake.person().drawn().is_empty(), "{line}");
    }
}

#[test]
fn the_settings_bound_how_long_a_text_is_and_how_many_there_are() {
    let marks = Marks {
        shapes_most: 3,
        text_chars: 5,
        ..Marks::default()
    };
    for mode in [Mode::DryRun, Mode::Guide, Mode::Background] {
        let mut fake = open();
        let mut bound = session(mode).with_marks(&marks);
        let long = go(&mut bound, &mut fake, "say \"123456\"");
        assert_eq!(stop_code(&long), Some(ErrorCode::InvalidCommand));
        let why = long.stopped.expect("a stop").error.message;
        assert!(why.contains("marks.text_chars"), "{why}");
        assert!(fake.person().drawn().is_empty(), "{mode:?}");
    }
    let mut fake = open();
    let mut bound = session(Mode::Guide).with_marks(&marks);
    // A circle and its text, and a text: three.
    let full = go(&mut bound, &mut fake, "circle #2 \"12345\"\nsay \"one\"");
    assert_eq!((full.done, full.stopped), (2, None));
    // A text in the place of the one before is no more than there were.
    let more = go(&mut bound, &mut fake, "say \"two\"\nbox #5");
    assert_eq!((more.done, stop_code(&more)), (1, Some(ErrorCode::Refused)));
    let why = more.stopped.expect("a stop").error.message;
    assert!(why.contains("marks.shapes_most"), "{why}");
    let drawing = last(&mut fake);
    assert_eq!((drawing.forms.len(), drawing.labels.len()), (1, 2));
}

#[test]
fn what_is_past_its_time_is_not_drawn_again() {
    let mut fake = open();
    let mut working = session(Mode::Background);
    go(&mut working, &mut fake, "circle #2 \"Save it\"");
    let drew = working
        .drawn
        .since
        .expect("it was drawn in a mode that acts");
    let over = Duration::from_secs(31);
    working.drawn.since = Some(drew.checked_sub(over).unwrap_or_else(Instant::now));
    go(&mut working, &mut fake, "say \"Done\"");
    let brief = last(&mut fake).brief.expect("it goes by itself");
    assert_eq!((brief.forms.len(), brief.labels.len()), (0, 1));
    assert_eq!(brief.labels[0].text, "agent: Done");
}

#[test]
fn the_bar_of_the_marks_stays_while_what_the_agent_drew_goes_by_itself() {
    let marks = Marks {
        state: true,
        ..Marks::default()
    };
    let mut fake = open();
    let mut working = session(Mode::Background).with_marks(&marks);
    let ran = go(&mut working, &mut fake, "say \"Saving\"\nclick #2");
    assert_eq!((ran.done, ran.stopped), (2, None));
    let drawing = last(&mut fake);
    let bar = &drawing.labels[0];
    assert!(bar.text.contains("waits for the agent"), "{bar:?}");
    assert_eq!(bar.at, At::Corner(Corner::TopRight));
    let brief = drawing.brief.expect("the text of the agent");
    assert_eq!(brief.labels[0].text, "agent: Saving");
    assert!(brief.stays <= Duration::from_secs(30));
}

#[test]
fn a_stop_takes_away_what_a_working_agent_drew() {
    let mut fake = open();
    let mut working = session(Mode::Background);
    go(&mut working, &mut fake, "say \"Saving\"");
    assert!(!last(&mut fake).is_empty());
    let (number, _) = working.observe(&mut fake).expect("the window is read");
    let now = Instant::now();
    fake.press(&[now, now]);
    let ran = working.run(&mut fake, number, &batch("say \"More\"\nclick #2"));
    let refused = match ran {
        Ok(ran) => stop_code(&ran),
        Err(error) => Some(error.code),
    };
    assert_eq!(refused, Some(ErrorCode::Refused));
    assert!(last(&mut fake).is_empty());
    assert!(fake.received().is_empty());
}

#[test]
fn a_line_that_draws_reaches_neither_the_gate_nor_the_executor() {
    for mode in ACTING {
        let mut fake = open();
        // The gate stops every line at an element that is disabled.
        let gated = go(&mut session(mode), &mut fake, "click #5");
        assert_eq!(stop_code(&gated), Some(ErrorCode::Refused), "{mode:?}");
        let lines = "circle #5 \"Greyed out\"\nclear";
        let ran = go(&mut session(mode), &mut fake, lines);
        assert_eq!((ran.done, ran.stopped, ran.began), (2, None, false));
        assert!(fake.received().is_empty() && fake.asked().is_empty());
    }
}

#[test]
fn a_stop_seen_in_the_middle_of_a_line_takes_away_what_the_agent_drew() {
    let mut fake = open();
    let mut working = session(Mode::Background);
    go(&mut working, &mut fake, "say \"Saving\"");
    assert!(!last(&mut fake).is_empty());
    let (number, _) = working.observe(&mut fake).expect("the window is read");
    let now = Instant::now();
    // The look before the batch sees no press: the one between the checks
    // of the line and its act does.
    fake.press(&[]);
    fake.press(&[now, now]);
    let ran = working.run(&mut fake, number, &batch("click #2"));
    let ran = ran.expect("the batch stops");
    assert_eq!((ran.done, stop_code(&ran)), (0, Some(ErrorCode::Refused)));
    assert!(fake.received().is_empty());
    assert!(last(&mut fake).is_empty());
}

#[test]
fn a_text_is_counted_as_it_is_shown() {
    // Five characters, one of which is shown as the eight of its escape.
    let line = "say \"ab\\u{202e}cd\"";
    for (most, code) in [(11, Some(ErrorCode::InvalidCommand)), (12, None)] {
        let marks = Marks {
            text_chars: most,
            ..Marks::default()
        };
        let mut fake = open();
        let mut bound = session(Mode::Guide).with_marks(&marks);
        let ran = go(&mut bound, &mut fake, line);
        assert_eq!(stop_code(&ran), code, "{most}");
    }
}
