//! A picture goes with a turn when the window has little to read, and none
//! goes that could show what the text of the window keeps back.

use std::time::Duration;

use super::fixtures::{TASK, Told, WINDOW, fake, handle, tree, unbound, window};
use super::step::{Step, Took};
use super::task::{Task, run};
use crate::config::{Limits, Run, ScreenshotSettings};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Capabilities, Role};
use crate::platform::fake::FakePlatform;
use crate::platform::{CaptureTarget, Captured, Platform, RawElement, Window};

/// The fixture desktop, with a picture of its window to take.
fn drawn() -> FakePlatform {
    let mut fake = fake();
    let picture = Captured {
        bounds: window().bounds,
        width: 800,
        height: 600,
        rgb: vec![9; 800 * 600 * 3],
    };
    fake.set_picture(CaptureTarget::Window(WINDOW), picture);
    fake
}

/// The fixture window with one more field, `name`, holding `value`.
fn with_field(name: &str, value: &str) -> RawElement {
    let mut field = RawElement::new(handle(9), Role::TextField, name);
    field.capabilities = Capabilities {
        set_value: true,
        ..Capabilities::default()
    };
    field.value = Some(value.to_owned());
    let mut root = tree("");
    root.children.push(field);
    root
}

/// A model with these replies that takes pictures.
fn sees(replies: &[&str]) -> Told {
    let mut model = Told::new(replies);
    model.sees = true;
    model
}

/// Runs the task on `fake` with `model`.
fn look(fake: &mut FakePlatform, model: &mut Told, few_elements: Option<usize>) -> Vec<Step> {
    let limits = Limits::default();
    let mut session = unbound(Mode::Drive, limits.clone(), fake);
    let pictures = few_elements.map(|few_elements| ScreenshotSettings {
        side_pixels: 400,
        few_elements,
    });
    let task = Task {
        words: TASK,
        run: &Run::default(),
        limits: &limits,
        app: None,
        pictures: pictures.as_ref(),
        plain: true,
        typed: &|| None,
    };
    let mut steps = Vec::new();
    let mut given = |_: &dyn Platform, _: Vec<Window>| -> Result<_, Error> { Ok(window()) };
    run(&task, &mut session, fake, model, &mut given, &mut |step| {
        steps.push(step);
    });
    steps
}

#[test]
fn a_window_with_little_to_read_brings_its_picture_and_a_pixel_can_be_named() {
    let mut fake = drawn();
    let mut model = sees(&["click 100,110", "wait 1", "fail \"enough\""]);
    let steps = look(&mut fake, &mut model, Some(10));
    assert_eq!(model.pictures, [Some((400, 300)); 3]);
    assert_eq!(fake.captured().len(), 3);
    assert!(steps.iter().all(|step| step.pictured));
    // The pixel 100,110 of a picture half as large is on `Save draft`.
    let Took::Lines { answer, .. } = &steps[0].took else {
        panic!("{:?}", steps[0]);
    };
    assert_eq!(answer.as_ref().map(|result| result.done), Ok(1));
}

#[test]
fn no_picture_goes_unasked_nor_beside_a_window_that_says_enough() {
    for (few, takes) in [
        (None, true),
        (Some(3), true),
        (Some(0), true),
        (Some(9), false),
    ] {
        let (mut fake, mut model) = (drawn(), sees(&["click 100,110"]));
        model.sees = takes;
        let steps = look(&mut fake, &mut model, few);
        assert_eq!(model.pictures[0], None, "{few:?}");
        assert!(!steps[0].pictured);
        assert!(fake.captured().is_empty());
        // And with none, no pixel names a place.
        let Took::Lines { answer, .. } = &steps[0].took else {
            panic!("{:?}", steps[0]);
        };
        assert_eq!(answer.as_ref().unwrap_err().code, ErrorCode::StaleRef);
    }
}

#[test]
fn no_picture_is_taken_of_what_the_text_keeps_back() {
    let mut password = with_field("Key", "");
    password.children[3].state.password = true;
    let mut unread = tree("");
    unread.state.page_unread = true;
    let mut withheld = tree("");
    withheld.state.page_withheld = true;
    let mut cut = tree("");
    cut.state.elements_unread = true;
    let card = with_field("Card number", "4111 1111 1111 1111");
    let called = with_field("Password", "shown by the app");
    for root in [password, card, called, unread, withheld, cut] {
        let mut fake = drawn();
        fake.set_window(window(), root);
        let mut model = sees(&["fail \"enough\""]);
        look(&mut fake, &mut model, Some(20));
        assert_eq!(model.pictures, [None]);
        assert!(fake.captured().is_empty());
    }
}

#[test]
fn a_picture_is_dropped_when_such_a_field_came_while_it_was_taken() {
    let mut fake = drawn();
    // It comes while the first read goes on, which does not see it.
    fake.reads_in(Duration::from_millis(10));
    let card = with_field("Card number", "4111 1111 1111 1111");
    fake.set_window_after(Duration::from_millis(5), window(), card);
    let mut model = sees(&["fail \"enough\""]);
    look(&mut fake, &mut model, Some(20));
    assert_eq!(fake.captured().len(), 1);
    assert_eq!(model.pictures, [None]);
    // The model is shown the window as it was read last.
    let (_, screen) = &model.shown[0];
    assert!(screen.contains("Card number"), "{screen}");
    assert!(!screen.contains("4111"), "{screen}");
}
