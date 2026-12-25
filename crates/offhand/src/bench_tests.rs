use std::path::PathBuf;
use std::time::Duration;

use offhand_core::config::{Config, Limits};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::{Bounds, Role};
use offhand_core::platform::fake::FakePlatform;
use offhand_core::platform::{CaptureTarget, Captured, ElementHandle, RawElement, WindowHandle};
use serde_json::{Value, json};

use crate::args::{BenchArgs, Cli, Pick, parse};
use crate::bench::{run, spread};
use crate::test_desktop::{MAIL_TITLE, bare, desktop, golden, printed, window};

/// What each step of three runs takes, in microseconds: the windows, the
/// snapshot, the text, the element and the capture of one run, then the
/// next run.
const THREE_RUNS: [u64; 15] = [
    1200, 84_000, 310, 2500, 15_000, 900, 148_000, 290, 2100, 12_000, 1000, 101_500, 305, 9999,
    13_250,
];

/// A clock on which the steps take `micros`, in the order they are taken,
/// and a second passes between one step and the next. No step is charged
/// for that second.
fn clock(micros: &[u64]) -> impl FnMut() -> Duration + use<> {
    let between = Duration::from_secs(1);
    let mut passes = micros
        .iter()
        .flat_map(|step| [between, Duration::from_micros(*step)])
        .collect::<Vec<_>>()
        .into_iter();
    let mut now = Duration::ZERO;
    move || {
        now += passes.next().expect("a time for each reading of the clock");
        now
    }
}

/// Gives `window` a picture, which a capture needs.
fn picture(platform: &mut FakePlatform, window: u64) {
    let bounds = Bounds {
        x: 0,
        y: 0,
        width: 2,
        height: 2,
    };
    let pixels = Captured {
        bounds,
        width: 2,
        height: 2,
        rgb: vec![200; 12],
    };
    platform.set_picture(CaptureTarget::Window(WindowHandle(window)), pixels);
}

/// The scripted desktop, where the mail window has a picture.
pub fn pictured() -> FakePlatform {
    let mut platform = desktop();
    picture(&mut platform, 103);
    platform
}

fn args(options: &[&str]) -> Result<BenchArgs, Error> {
    let line = ["bench"].iter().chain(options);
    let Cli::Bench(args) = parse(line.map(|arg| (*arg).to_owned()))? else {
        panic!("expected bench");
    };
    Ok(args)
}

/// Runs `offhand bench` with `options` against `platform`, on a clock where
/// every step takes a millisecond.
fn bench_on(
    platform: &mut FakePlatform,
    limits: &Limits,
    options: &[&str],
) -> Result<(String, Value), Error> {
    let config = Config {
        limits: limits.clone(),
        ..Config::default()
    };
    let mut now = Duration::ZERO;
    let mut steady = || {
        now += Duration::from_micros(500);
        now
    };
    run(&args(options).unwrap(), &config, platform, &mut steady)
}

fn bench(options: &[&str]) -> Result<(String, Value), Error> {
    bench_on(&mut pictured(), &Limits::default(), options)
}

fn three_runs() -> (String, Value) {
    let args = args(&["--runs", "3"]).unwrap();
    let config = Config::default();
    run(&args, &config, &mut pictured(), &mut clock(&THREE_RUNS)).unwrap()
}

#[test]
fn prints_the_sizes_and_the_times_as_text() {
    assert_eq!(three_runs().0, golden("bench.txt"));
}

#[test]
fn prints_the_sizes_and_the_times_as_json() {
    assert_eq!(printed("bench", three_runs().1), golden("bench.json"));
}

#[test]
fn a_run_asks_the_platform_four_times_and_acts_on_nothing() {
    let failure = || Error::new(ErrorCode::Io, "one request too many");
    let mut platform = pictured();
    platform.fail_after(8, failure());
    bench_on(&mut platform, &Limits::default(), &["--runs", "2"]).unwrap();
    assert!(platform.received().is_empty());
    assert!(platform.asked().is_empty());
    assert!(platform.watched().is_empty());

    // The same failure, one request sooner, is the capture of the last run.
    let mut platform = pictured();
    platform.fail_after(7, failure());
    let error = bench_on(&mut platform, &Limits::default(), &["--runs", "2"]).unwrap_err();
    assert_eq!(error, failure());
}

#[test]
fn with_no_choice_it_measures_the_window_that_has_the_keyboard() {
    let (_, data) = bench(&[]).unwrap();
    assert_eq!(data["window"]["handle"], 103);
    assert_eq!(
        data["runs"], 5,
        "what `bench.runs` is unless a file sets it"
    );
    let mut config = Config::default();
    config.bench.runs = 2;
    let mut now = Duration::ZERO;
    let mut steady = || {
        now += Duration::from_micros(500);
        now
    };
    let (_, data) = run(&args(&[]).unwrap(), &config, &mut pictured(), &mut steady).unwrap();
    assert_eq!(data["runs"], 2);

    let mut none = pictured();
    none.set_window(window(103, "mail", MAIL_TITLE), bare(MAIL_TITLE));
    let error = bench_on(&mut none, &Limits::default(), &[]).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidArgs);
    assert_eq!(
        error.message,
        "no window has the keyboard; `offhand windows` lists the open windows"
    );
}

#[test]
fn the_window_is_chosen_as_for_observe() {
    for options in [
        &["--window", "103"][..],
        &["--app", "MAIL"],
        &["--title", "inbox"],
    ] {
        let (_, data) = bench(options).unwrap();
        assert_eq!(data["window"]["handle"], 103, "{options:?}");
    }
    let error = bench(&["--app", "notepad"]).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidArgs);
    assert_eq!(
        error.message,
        "more than one window belongs to the app `notepad`: 101, 102; choose one with --window"
    );
}

#[test]
fn it_reads_again_the_first_control_that_takes_a_command() {
    let (_, data) = bench(&[]).unwrap();
    assert_eq!(data["reread"], 2);

    // A window with nothing in it: the window itself is read again.
    let mut platform = FakePlatform::new();
    let mut empty = window(7, "app", "Empty");
    empty.focused = true;
    platform.set_window(empty, bare("Empty"));
    picture(&mut platform, 7);
    let (text, data) = bench_on(&mut platform, &Limits::default(), &["--runs", "1"]).unwrap();
    assert_eq!(data["reread"], 1);
    assert_eq!(
        data["snapshot"],
        json!({ "elements": 1, "printed": 1, "chars": 18 })
    );
    assert!(text.contains("\nsnapshot 1 elements, 1 printed, 18 characters\n"));
    // One run: its time is the fastest, the median and the slowest.
    let once = json!({ "fastest": 0.5, "median": 0.5, "slowest": 0.5 });
    assert_eq!(data["millis"]["snapshot"], once);

    // A window that takes a command itself: the control inside it is read.
    let mut root = bare("Empty");
    root.capabilities.focus = true;
    let mut ok = RawElement::new(ElementHandle(9), Role::Button, "OK");
    ok.capabilities.press = true;
    root.children = vec![ok];
    let mut dialog = window(7, "app", "Empty");
    dialog.focused = true;
    platform.set_window(dialog, root);
    let (_, data) = bench_on(&mut platform, &Limits::default(), &["--runs", "1"]).unwrap();
    assert_eq!(data["reread"], 2);
}

#[test]
fn the_size_is_that_of_the_text_after_the_cap() {
    let limits = Limits {
        snapshot_elements: 2,
        ..Limits::default()
    };
    let (_, data) = bench_on(&mut pictured(), &limits, &[]).unwrap();
    let cut = "#1 window \"Inbox (2)\\n#1 button \\\"OK\\\" click\"\n #2 button \"Send\" click focus\ncut after #2: 2 of 8 elements\n";
    let size = json!({ "elements": 8, "printed": 2, "chars": cut.chars().count() });
    assert_eq!(data["snapshot"], size);
}

#[test]
fn a_failed_step_ends_the_bench_with_its_code() {
    // No picture is scripted, as for a minimised window.
    let error = bench_on(&mut desktop(), &Limits::default(), &[]).unwrap_err();
    assert_eq!(error.code, ErrorCode::Unsupported);

    let mut platform = pictured();
    platform.fail_next(Error::new(ErrorCode::PermissionMissing, "no access"));
    let error = bench_on(&mut platform, &Limits::default(), &[]).unwrap_err();
    assert_eq!(error.code, ErrorCode::PermissionMissing);

    let none = BenchArgs {
        runs: Some(0),
        ..BenchArgs::default()
    };
    let error = run(&none, &Config::default(), &mut pictured(), &mut clock(&[])).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidArgs);
    assert_eq!(error.message, "bench needs one run at least");
}

#[test]
fn spread_is_the_fastest_the_median_and_the_slowest() {
    let micros = |times: &[u64]| -> Vec<Duration> {
        times.iter().copied().map(Duration::from_micros).collect()
    };
    assert_eq!(spread(micros(&[30, 10, 20])), *micros(&[10, 20, 30]));
    // Halfway between the two in the middle.
    assert_eq!(spread(micros(&[40, 10, 21, 20])), {
        let half = Duration::from_nanos(20_500);
        [Duration::from_micros(10), half, Duration::from_micros(40)]
    });
    assert_eq!(spread(micros(&[7])), *micros(&[7, 7, 7]));
    assert_eq!(spread(micros(&[9, 3])), *micros(&[3, 6, 9]));
}

#[test]
fn reads_its_options() {
    let parsed = args(&["--title", "inbox", "--json", "--config", "c.toml"]).unwrap();
    let expected = BenchArgs {
        pick: Pick::Title("inbox".to_owned()),
        runs: None,
        line: None,
        config: Some(PathBuf::from("c.toml")),
        json: true,
    };
    assert_eq!(parsed, expected);
    assert_eq!(args(&["--runs", "12"]).unwrap().runs, Some(12));
    assert_eq!(
        args(&["--window", "7"]).unwrap().pick,
        Pick::Handle(WindowHandle(7))
    );
    let help = parse(["bench", "--help"].map(str::to_owned).into_iter());
    assert_eq!(help.unwrap(), Cli::Help);
    // The help text names the default it does not read from the settings.
    let help = crate::HELP.split_whitespace().collect::<Vec<_>>().join(" ");
    let default = Config::default().bench.runs;
    assert!(help.contains(&format!(
        "(default: bench.runs in the config, {default} unless set)"
    )));

    let refusal = |options: &[&str]| {
        let error = args(options).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidArgs, "{options:?}");
        error.message
    };
    for count in ["0", "-1", "1.5", "many", ""] {
        let message = format!("--runs needs a count of runs, 1 or more, not `{count}`");
        assert_eq!(refusal(&["--runs", count]), message);
    }
    assert_eq!(refusal(&["--runs"]), "--runs needs a value");
    assert_eq!(
        refusal(&["--app", "mail", "--title", "inbox"]),
        "give at most one of --window, --app and --title"
    );
    // It writes no file, and what `--line` runs is in background mode.
    assert_eq!(refusal(&["--out", "b.json"]), "unknown option `--out`");
    assert_eq!(refusal(&["--mode", "drive"]), "unknown option `--mode`");
    assert_eq!(refusal(&["extra"]), "unexpected argument `extra`");
}
