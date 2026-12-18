use std::fs;
use std::path::PathBuf;

use offhand_core::config::Config;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Bounds;
use offhand_core::platform::fake::FakePlatform;
use offhand_core::platform::{CaptureTarget, Captured, WindowHandle};
use serde_json::{Value, json};

use crate::args::{Cli, Pick, ScreenshotArgs, parse};
use crate::screenshot::run;
use crate::test_desktop::{MAIL_TITLE, bare, desktop, golden, printed, window};

/// A file in the temporary folder, removed when the test ends.
pub struct Out(pub PathBuf);

impl Out {
    pub fn new(test: &str) -> Self {
        let name = format!("offhand-screenshot-{}-{test}.png", std::process::id());
        Self(std::env::temp_dir().join(name))
    }

    /// The size the PNG file says it has, or nothing when no file is there.
    pub fn size(&self) -> Option<(u32, u32)> {
        let file = fs::read(&self.0).ok()?;
        assert_eq!(file[..8], *b"\x89PNG\r\n\x1a\n");
        let number =
            |at: usize| u32::from_be_bytes([file[at], file[at + 1], file[at + 2], file[at + 3]]);
        Some((number(16), number(20)))
    }
}

impl Drop for Out {
    fn drop(&mut self) {
        _ = fs::remove_file(&self.0);
    }
}

fn args(out: &Out, options: &[&str]) -> Result<Cli, Error> {
    let out = out.0.display().to_string();
    let line = ["screenshot", "--out", &out]
        .into_iter()
        .chain(options.iter().copied());
    parse(line.map(str::to_owned))
}

/// A picture of `width` by `height` pixels of the place `bounds`.
fn picture(bounds: Bounds, width: u32, height: u32) -> Captured {
    Captured {
        bounds,
        width,
        height,
        rgb: vec![200; width as usize * height as usize * 3],
    }
}

/// The scripted desktop, where the mail window, 800 by 600 points on a
/// display to the left, has a picture, and so has display 1.
pub fn pictured() -> FakePlatform {
    let mut platform = desktop();
    let mail = Bounds {
        x: -1280,
        y: 0,
        width: 800,
        height: 600,
    };
    platform.set_picture(
        CaptureTarget::Window(WindowHandle(103)),
        picture(mail, 800, 600),
    );
    let main = Bounds {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    platform.set_picture(CaptureTarget::Display(1), picture(main, 1920, 1080));
    platform
}

/// A config whose screenshots have at most `side` pixels on a side.
pub fn capped(side: u32) -> Config {
    let mut config = Config::default();
    config.screenshot.side_pixels = side;
    config
}

/// Runs `offhand screenshot` with `options` against `platform`.
fn shoot(
    platform: &mut FakePlatform,
    config: &Config,
    out: &Out,
    options: &[&str],
) -> Result<(String, Value), Error> {
    let Cli::Screenshot(args) = args(out, options).unwrap() else {
        panic!("expected screenshot");
    };
    run(&args, config, platform)
}

#[test]
fn prints_the_window_and_where_its_pixels_are_as_text() {
    let out = Out::new("text");
    let (text, _) = shoot(&mut pictured(), &capped(400), &out, &[]).unwrap();
    assert_eq!(text, golden("screenshot.txt"));
    assert_eq!(out.size(), Some((400, 300)));
}

#[test]
fn prints_the_window_and_where_its_pixels_are_as_json() {
    let out = Out::new("json");
    let (_, data) = shoot(&mut pictured(), &capped(400), &out, &[]).unwrap();
    assert_eq!(printed("screenshot", data), golden("screenshot.json"));
}

#[test]
fn a_picture_within_the_cap_is_written_as_captured() {
    let out = Out::new("whole");
    let (text, data) = shoot(
        &mut pictured(),
        &Config::default(),
        &out,
        &["--app", "mail"],
    )
    .unwrap();
    let mapping =
        "image 800x600 pixels\nscreen -1280,0 800x600 points\nscale 1 1 points per pixel\n";
    assert_eq!(text.split_once('\n').map(|(_, rest)| rest), Some(mapping));
    assert_eq!(data["scaled_down"], false);
    assert_eq!(data["image"], data["captured"]);
    assert_eq!(out.size(), Some((800, 600)));
}

#[test]
fn display_captures_a_whole_display_in_place_of_a_window() {
    let out = Out::new("display");
    let (text, data) = shoot(&mut pictured(), &capped(960), &out, &["--display", "1"]).unwrap();
    assert_eq!(text, golden("screenshot_display.txt"));
    assert_eq!(data["display"], 1);
    assert_eq!(data["window"], Value::Null);
    assert_eq!(data["image"], json!({ "width": 960, "height": 540 }));
    assert_eq!(data["scale"], json!({ "x": 2.0, "y": 2.0 }));
    assert_eq!(out.size(), Some((960, 540)));

    let none = Out::new("no-display");
    let error = shoot(&mut pictured(), &capped(960), &none, &["--display", "2"]).unwrap_err();
    assert_eq!(error.code, ErrorCode::StaleRef);
    assert_eq!(none.size(), None);
}

#[test]
fn with_no_window_and_no_display_chosen_it_captures_nothing() {
    // No window has the keyboard, and no display was asked for.
    let mut platform = pictured();
    platform.set_window(window(103, "mail", MAIL_TITLE), bare(MAIL_TITLE));
    let out = Out::new("nothing");
    let error = shoot(&mut platform, &Config::default(), &out, &[]).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidArgs);
    assert_eq!(
        error.message,
        "no window has the keyboard; `offhand windows` lists the open windows, and --display \
         captures a whole display"
    );
    assert_eq!(out.size(), None);

    // Two windows fit: neither is captured.
    let error = shoot(
        &mut pictured(),
        &Config::default(),
        &out,
        &["--app", "notepad"],
    )
    .unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidArgs);
    assert!(
        error
            .message
            .ends_with("101, 102; choose one with --window")
    );
    assert_eq!(out.size(), None);
}

#[test]
fn a_platform_that_gives_no_picture_writes_no_file() {
    let out = Out::new("refused");
    // The fake has no picture of this window, as of a minimised one.
    let error = shoot(
        &mut pictured(),
        &Config::default(),
        &out,
        &["--window", "101"],
    )
    .unwrap_err();
    assert_eq!(error.code, ErrorCode::Unsupported);
    let mut platform = pictured();
    platform.fail_next(Error::new(ErrorCode::PermissionMissing, "no access"));
    let error = shoot(&mut platform, &Config::default(), &out, &[]).unwrap_err();
    assert_eq!(error.code, ErrorCode::PermissionMissing);
    assert_eq!(out.size(), None);
}

#[test]
fn a_file_that_cannot_be_written_is_an_error_that_names_it() {
    let folder = Out::new("absent-folder");
    let out = Out(folder.0.join("picture.png"));
    let error = shoot(&mut pictured(), &Config::default(), &out, &[]).unwrap_err();
    assert_eq!(error.code, ErrorCode::Io);
    assert!(error.message.contains("picture.png"), "{}", error.message);
}

#[test]
fn the_arguments_choose_a_file_and_a_window_or_a_display() {
    let out = Out::new("args");
    let parsed = args(&out, &["--title", "inbox", "--json", "--config", "c.toml"]).unwrap();
    let expected = ScreenshotArgs {
        out: out.0.clone(),
        pick: Pick::Title("inbox".to_owned()),
        display: None,
        config: Some(PathBuf::from("c.toml")),
        json: true,
    };
    assert_eq!(parsed, Cli::Screenshot(expected));
    let Cli::Screenshot(parsed) = args(&out, &["--display", "2"]).unwrap() else {
        panic!("expected screenshot");
    };
    assert_eq!((parsed.display, parsed.pick), (Some(2), Pick::Keyboard));
    assert_eq!(args(&out, &["--help"]).unwrap(), Cli::Help);

    let refusal = |options: &[&str]| {
        let error = args(&out, options).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidArgs, "{options:?}");
        error.message
    };
    assert_eq!(
        refusal(&["--display", "1", "--window", "101"]),
        "give a window or --display, not both"
    );
    assert_eq!(
        refusal(&["--app", "mail", "--title", "inbox"]),
        "give at most one of --window, --app and --title"
    );
    for number in ["0", "-1", "main", ""] {
        let message = format!("--display needs the number of a display, such as 1, not `{number}`");
        assert_eq!(refusal(&["--display", number]), message);
    }
    assert_eq!(refusal(&["--display"]), "--display needs a value");
    assert_eq!(
        refusal(&["--interactive"]),
        "unknown option `--interactive`"
    );
    assert_eq!(refusal(&["extra"]), "unexpected argument `extra`");

    // The file is asked for by name: there is no place it goes by default.
    let error = parse(
        ["screenshot", "--display", "1"]
            .map(str::to_owned)
            .into_iter(),
    )
    .unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidArgs);
    assert_eq!(
        error.message,
        "screenshot needs --out <file.png>, the file to write"
    );
}
