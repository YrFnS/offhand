//! `upload "file"`: the person is asked about every file, and it goes to the
//! dialog they were asked about or to none.

use std::fs;
use std::path::PathBuf;

use super::fixtures::{MODES, WINDOW, batch, fake, session, stop_code, window};
use super::{BatchResult, Session};
use crate::config::Limits;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::fake::FakePlatform;
use crate::platform::{Answer, Window, WindowHandle};
use crate::text::quote;

const DIALOG: WindowHandle = WindowHandle(8);

/// A file of the test's own, gone with it.
struct File(PathBuf);

impl File {
    fn new(test: &str) -> Self {
        let name = format!("offhand upload {test} {}.txt", std::process::id());
        let path = std::env::temp_dir().join(name);
        fs::write(&path, "x").expect("a file is written");
        Self(path)
    }

    fn path(&self) -> String {
        self.0.to_str().expect("a path that is text").to_owned()
    }

    fn line(&self) -> String {
        format!("upload {}", quote(&self.path(), usize::MAX))
    }
}

impl Drop for File {
    fn drop(&mut self) {
        _ = fs::remove_file(&self.0);
    }
}

fn asks(fake: &mut FakePlatform, keeps: bool) {
    let dialog = Window {
        handle: DIALOG,
        title: "Open".to_owned(),
        focused: false,
        ..window()
    };
    fake.set_file_dialog(WINDOW, dialog, keeps);
}

fn go(session: &mut Session, fake: &mut FakePlatform, lines: &str) -> BatchResult {
    let (number, _) = session.observe(fake).expect("the window is read");
    session.run(fake, number, &batch(lines)).expect("it runs")
}

fn why(ran: BatchResult) -> Error {
    ran.stopped.expect("the batch stopped").error
}

#[test]
fn a_file_goes_to_the_dialog_once_the_person_said_yes() {
    let file = File::new("yes");
    for mode in [Mode::Background, Mode::Auto, Mode::Drive] {
        let mut fake = fake();
        asks(&mut fake, false);
        fake.answer(Answer::Yes);
        let ran = go(&mut session(mode), &mut fake, &file.line());
        assert_eq!((ran.done, &ran.stopped), (1, &None), "{mode:?}");
        assert_eq!(fake.uploaded(), [file.path()]);
        let [(asked, _)] = fake.asked() else {
            panic!("one question: {:?}", fake.asked());
        };
        let name = file.0.file_name().and_then(|name| name.to_str());
        let name = name.expect("a name");
        let reason = format!("Reason: hands over the file \"{name}\", in ");
        assert!(asked.contains(&reason), "{asked}");
        let to = "to \"Mail\", whose window is called";
        assert!(asked.contains(to), "{asked}");
    }
}

#[test]
fn without_a_yes_no_file_goes_anywhere() {
    let file = File::new("no");
    for answer in [Answer::No, Answer::TimedOut] {
        let mut fake = fake();
        asks(&mut fake, false);
        fake.answer(answer);
        let ran = go(&mut session(Mode::Background), &mut fake, &file.line());
        assert_eq!(stop_code(&ran), Some(ErrorCode::NeedsConfirm));
        assert!(fake.uploaded().is_empty());
    }
    // A dry run asks nobody and hands nothing over.
    let mut fake = fake();
    asks(&mut fake, false);
    let ran = go(&mut session(Mode::DryRun), &mut fake, &file.line());
    assert_eq!(stop_code(&ran), Some(ErrorCode::NeedsConfirm));
    assert!(fake.asked().is_empty() && fake.uploaded().is_empty());
}

#[test]
fn nobody_is_asked_where_no_dialog_asks_or_no_file_is_named() {
    let file = File::new("none");
    for mode in MODES {
        let mut fake = fake();
        fake.answer(Answer::Yes);
        let ran = go(&mut session(mode), &mut fake, &file.line());
        assert_eq!(stop_code(&ran), Some(ErrorCode::Refused), "{mode:?}");
        assert!(why(ran).message.contains("no dialog"));
        asks(&mut fake, false);
        let folder = std::env::temp_dir();
        for path in [
            "notes.txt",
            r"\\server\share\notes.txt",
            "//server/share/notes.txt",
            folder.to_str().expect("a path that is text"),
            &format!("{}.gone", file.path()),
        ] {
            let line = format!("upload {}", quote(path, usize::MAX));
            let ran = go(&mut session(mode), &mut fake, &line);
            assert_eq!(stop_code(&ran), Some(ErrorCode::InvalidCommand), "{path}");
        }
        assert!(fake.asked().is_empty() && fake.uploaded().is_empty());
    }
}

#[test]
fn a_dialog_that_stays_open_is_told() {
    let file = File::new("stays");
    let mut fake = fake();
    asks(&mut fake, true);
    fake.answer(Answer::Yes);
    let mut session = session(Mode::Background).with_pause(fake.sleeper());
    let ran = go(&mut session, &mut fake, &file.line());
    assert_eq!(stop_code(&ran), Some(ErrorCode::Refused));
    assert!(why(ran).message.contains("still open"));
}

#[test]
fn another_dialog_than_the_one_asked_about_gets_nothing() {
    let file = File::new("other");
    let mut fake = fake();
    asks(&mut fake, false);
    let session = session(Mode::Background);
    let command = &batch(&file.line())[0];
    let asked_about = session.uploading(&mut fake, command);
    let asked_about = asked_about.expect("it is read").expect("an upload");
    let hand_over = |fake: &mut FakePlatform| {
        let limits = Limits::default();
        super::upload::perform(fake, &asked_about, &limits, &mut |_, _| Ok(()))
    };
    fake.close(DIALOG);
    let gone = hand_over(&mut fake).expect_err("the dialog is gone");
    assert_eq!(gone.code, ErrorCode::StaleRef);
    let other = Window {
        handle: WindowHandle(9),
        ..window()
    };
    fake.set_file_dialog(WINDOW, other, false);
    let other = hand_over(&mut fake).expect_err("another dialog");
    assert_eq!(other.code, ErrorCode::StaleRef);
    assert!(fake.uploaded().is_empty());
}
