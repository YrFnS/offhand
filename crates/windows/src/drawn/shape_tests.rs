//! Where the labels of a drawing go, how large its window is, what is written
//! in a label and in which order the parts of a drawing are painted. No window
//! is made: a text measures eight pixels to each of its units here.

use std::time::Duration;

use offhand_core::config::Corner;
use offhand_core::perception::Bounds;
use offhand_core::platform::{At, Brief, Colour, Display, Drawing, Form, Label};
use offhand_core::text::{is_invisible, is_unprintable};

use super::paint::Text;
use super::shape::{layers, place, whole};

const fn at(x: i32, y: i32, width: u32, height: u32) -> Bounds {
    Bounds {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn a_label_stays_on_its_display() {
    let display = Display {
        number: 1,
        primary: true,
        bounds: at(-1000, 100, 1000, 800),
        scale_percent: 150,
    };
    let size = (200, 40);
    for (asked, x, y) in [
        (At::Corner(Corner::TopLeft), -982, 118),
        (At::Corner(Corner::TopRight), -218, 118),
        (At::Corner(Corner::BottomLeft), -982, 842),
        (At::Corner(Corner::BottomRight), -218, 842),
        (At::Point(-500, 300), -500, 300),
        (At::Point(-50, 890), -200, 860),
        (At::Point(-5000, 0), -1000, 100),
    ] {
        assert_eq!(place(asked, size, &display), at(x, y, 200, 40), "{asked:?}");
    }
    // One larger than the display begins where that begins.
    let large = place(At::Point(-10, 200), (5000, 40), &display);
    assert_eq!((large.x, large.y), (-1000, 200));
}

#[test]
fn the_window_holds_all_that_is_drawn_and_no_more() {
    assert_eq!(whole(&[]), None);
    let places = [at(-10, 5, 20, 5), at(100, -40, 1, 1)];
    assert_eq!(whole(&places), Some([-10, -40, 101, 10]));
}

fn written(text: &Text) -> String {
    String::from_utf16(&text.units).expect("it is text")
}

#[test]
fn nothing_in_a_text_ends_its_line_reorders_it_or_hides_in_it() {
    let ends = [
        '\n', '\r', '\t', '\0', '\u{1b}', '\u{85}', '\u{2028}', '\u{2029}',
    ];
    let reorders = "\u{202a}\u{202b}\u{202c}\u{202d}\u{202e}\u{2066}\u{2067}\u{2068}\u{2069}\
                    \u{200e}\u{200f}\u{61c}";
    let hides = "\u{200b}\u{200c}\u{200d}\u{2060}\u{feff}\u{ad}";
    for c in ends
        .into_iter()
        .chain(reorders.chars())
        .chain(hides.chars())
    {
        let text = Text::new(&format!("agent: Press{c}Save"), 100);
        let escape = format!("agent: Press\\u{{{:x}}}Save", u32::from(c));
        assert_eq!(written(&text), escape, "{c:?}");
    }
    // What is written so already is written the same.
    let twice = Text::new("agent: Press\\u{202e}Save", 100);
    assert_eq!(written(&twice), "agent: Press\\u{202e}Save");
}

#[test]
fn what_offhand_shows_is_painted_over_what_an_agent_drew() {
    let display = Display {
        number: 1,
        primary: true,
        bounds: at(0, 0, 1920, 1080),
        scale_percent: 100,
    };
    let label = |text: &str, at| Label {
        text: text.to_owned(),
        colour: Colour::Blue,
        at,
    };
    let form = |colour, part| Form {
        colour,
        parts: vec![part],
    };
    // A frame of offhand's around an element, and its bar; and a text of the
    // agent's at the same place, with a line break in it.
    let drawing = Drawing {
        forms: vec![form(Colour::Blue, at(96, 96, 208, 4))],
        labels: vec![label(
            "offhand  line 1: click",
            At::Corner(Corner::TopRight),
        )],
        brief: Some(Brief {
            forms: vec![form(Colour::Red, at(90, 90, 40, 40))],
            labels: vec![label("agent: over\nthe frame", At::Point(100, 90))],
            stays: Duration::from_secs(30),
        }),
    };
    let measure = |text: &Text| (text.wide(8 * text.units.len() as u32), 24);
    let painted = layers(&drawing, &[display], &measure);
    let lines = |at: usize| painted[at].lines.iter().map(|line| written(&line.text));
    let colours = |at: usize| painted[at].parts.iter().map(|(_, colour)| *colour);
    assert_eq!(painted.len(), 2);
    let agents: Vec<String> = lines(0).collect();
    assert_eq!(agents, ["agent: over\\u{a}the frame"]);
    assert_eq!(colours(0).collect::<Vec<_>>(), [Colour::Red.rgb()]);
    let own: Vec<String> = lines(1).collect();
    assert_eq!(own, ["offhand  line 1: click"]);
    assert_eq!(colours(1).collect::<Vec<_>>(), [Colour::Blue.rgb()]);
    let all = painted.iter().flat_map(|laid| &laid.lines);
    let unsafe_to_show = |c: char| is_unprintable(c) || is_invisible(c);
    assert!(
        all.clone()
            .all(|line| !written(&line.text).contains(unsafe_to_show))
    );
    // With nothing that goes by itself there is the one layer.
    let lasting = drawing.left(Duration::MAX);
    assert_eq!(layers(&lasting, &[display], &measure).len(), 1);
}

#[test]
fn a_label_is_no_wider_than_1200_pixels_at_100_percent() {
    for (percent, most) in [(100, 1200), (200, 2400)] {
        let text = Text::new("agent: Saving the file", percent);
        let beside = 2 * 8 * percent / 100;
        assert_eq!(text.wide(700), 700 + beside, "{percent}");
        assert_eq!(text.wide(most), most + beside, "{percent}");
        assert_eq!(text.wide(5 * most), most + beside, "{percent}");
    }
}
