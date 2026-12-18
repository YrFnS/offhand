//! Command-line argument parsing.

mod values;

use std::path::PathBuf;

use offhand_core::desktop::Desktop;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::perception::Filter;
use offhand_core::platform::WindowHandle;

pub use self::values::role;
use self::values::{display, element, handle, runs};

/// What the user asked for.
#[derive(Debug, PartialEq, Eq)]
pub enum Cli {
    Act(ActArgs),
    /// `act` with `--desktop`: the desktop this run names.
    ActOn(Desktop, ActArgs),
    /// `act` with `--no-watch`, and the desktop this run names, if any.
    ActNoWatch(Option<Desktop>, ActArgs),
    Apps(ListArgs),
    Bench(BenchArgs),
    Displays(ListArgs),
    Doctor(DoctorArgs),
    Mcp(McpArgs),
    /// `mcp` with `--desktop`: the desktop the server's session works on.
    McpOn(Desktop, McpArgs),
    /// `mcp` with `--no-watch`, and the desktop it names, if any.
    McpNoWatch(Option<Desktop>, McpArgs),
    Observe(ObserveArgs),
    Screenshot(ScreenshotArgs),
    Skill,
    Windows(WindowsArgs),
    Help,
    Version,
}

impl Cli {
    /// What an `act` or `mcp` line said of where it runs: the desktop
    /// `--desktop` named, if it named one, and whether `--no-watch` was
    /// given. Neither for any other command, which takes neither option.
    pub const fn place(&self) -> (Option<Desktop>, bool) {
        match self {
            Self::ActOn(desktop, _) | Self::McpOn(desktop, _) => (Some(*desktop), false),
            Self::ActNoWatch(desktop, _) | Self::McpNoWatch(desktop, _) => (*desktop, true),
            Self::Act(_)
            | Self::Apps(_)
            | Self::Bench(_)
            | Self::Displays(_)
            | Self::Doctor(_)
            | Self::Mcp(_)
            | Self::Observe(_)
            | Self::Screenshot(_)
            | Self::Skill
            | Self::Windows(_)
            | Self::Help
            | Self::Version => (None, false),
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ActArgs {
    /// One command line per entry.
    pub lines: Vec<String>,
    pub stdin: bool,
    pub mode: Option<Mode>,
    /// The window a real mode acts on. A dry run reads no window.
    pub pick: Pick,
    /// The mark `observe` printed for the snapshot the lines' refs are from.
    pub snapshot: Option<String>,
    pub config: Option<PathBuf>,
    pub json: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct McpArgs {
    /// How the server's one session acts, for its whole life.
    pub mode: Option<Mode>,
    pub config: Option<PathBuf>,
    /// Print the entry each harness needs to start this server, and stop.
    pub print_config: bool,
    /// Serve only the tools that change nothing.
    pub read_only: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct DoctorArgs {
    pub config: Option<PathBuf>,
    pub json: bool,
}

/// The options of `apps` and of `displays`, which list and take no other.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ListArgs {
    pub config: Option<PathBuf>,
    pub json: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct WindowsArgs {
    pub config: Option<PathBuf>,
    pub json: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ObserveArgs {
    pub pick: Pick,
    /// Which elements of the window to print.
    pub filter: Filter,
    /// The file a picture of the window is written to, when one is asked for.
    pub screenshot: Option<PathBuf>,
    pub config: Option<PathBuf>,
    pub json: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ScreenshotArgs {
    /// The file the picture is written to.
    pub out: PathBuf,
    /// The window to capture, when no display is asked for.
    pub pick: Pick,
    /// The number of the display to capture in place of a window.
    pub display: Option<u32>,
    pub config: Option<PathBuf>,
    pub json: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct BenchArgs {
    /// The window to measure.
    pub pick: Pick,
    /// How many times each step is measured: one at least.
    pub runs: u32,
    pub config: Option<PathBuf>,
    pub json: bool,
}

/// Which window `observe` reads, `screenshot` captures, `bench` measures
/// and `act` acts on.
#[derive(Debug, Default, PartialEq, Eq)]
pub enum Pick {
    /// The window that has the keyboard.
    #[default]
    Keyboard,
    Handle(WindowHandle),
    /// The app's whole name, ignoring case.
    App(String),
    /// Text the title contains, ignoring case.
    Title(String),
}

pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Cli, Error> {
    let Some(command) = args.next() else {
        return Ok(Cli::Help);
    };
    match command.as_str() {
        "act" => act(args),
        "apps" => list(args, Cli::Apps),
        "bench" => bench(args),
        "displays" => list(args, Cli::Displays),
        "doctor" => doctor(args),
        "mcp" => mcp(args),
        "observe" => observe(args),
        "screenshot" => screenshot(args),
        // It prints one file and takes no option, `--json` included.
        "skill" => match args.next().as_deref() {
            None => Ok(Cli::Skill),
            Some("--help" | "-h") => Ok(Cli::Help),
            Some(other) => Err(unexpected(other)),
        },
        "windows" => windows(args),
        "help" | "--help" | "-h" => Ok(Cli::Help),
        "version" | "--version" | "-V" => Ok(Cli::Version),
        other => Err(invalid(format!("unknown command `{other}`"))),
    }
}

fn act(mut args: impl Iterator<Item = String>) -> Result<Cli, Error> {
    let (mut parsed, mut desktop, mut no_watch) = (ActArgs::default(), None, false);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => return Ok(Cli::Help),
            "--json" => parsed.json = true,
            "--stdin" => parsed.stdin = true,
            "--no-watch" => no_watch = true,
            "--mode" => parsed.mode = Some(value(&mut args, "--mode")?.parse()?),
            "--desktop" => desktop = Some(value(&mut args, "--desktop")?.parse()?),
            "--config" => parsed.config = Some(PathBuf::from(value(&mut args, "--config")?)),
            "--window" => {
                let handle = handle(&value(&mut args, "--window")?)?;
                pick(&mut parsed.pick, Pick::Handle(handle))?;
            }
            "--app" => pick(&mut parsed.pick, Pick::App(value(&mut args, "--app")?))?,
            "--title" => pick(&mut parsed.pick, Pick::Title(value(&mut args, "--title")?))?,
            "--snapshot" => parsed.snapshot = Some(value(&mut args, "--snapshot")?),
            "--" => parsed.lines.extend(args.by_ref()),
            option if option.starts_with("--") => {
                return Err(invalid(format!("unknown option `{option}`")));
            }
            _ => parsed.lines.push(arg),
        }
    }
    if parsed.stdin != parsed.lines.is_empty() {
        return Err(invalid(
            "give command lines as arguments or pass --stdin, one or the other".to_owned(),
        ));
    }
    Ok(match desktop {
        _ if no_watch => Cli::ActNoWatch(desktop, parsed),
        Some(desktop) => Cli::ActOn(desktop, parsed),
        None => Cli::Act(parsed),
    })
}

fn mcp(mut args: impl Iterator<Item = String>) -> Result<Cli, Error> {
    let (mut parsed, mut desktop, mut no_watch) = (McpArgs::default(), None, false);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => return Ok(Cli::Help),
            "--no-watch" => no_watch = true,
            "--mode" => parsed.mode = Some(value(&mut args, "--mode")?.parse()?),
            "--desktop" => desktop = Some(value(&mut args, "--desktop")?.parse()?),
            "--config" => parsed.config = Some(PathBuf::from(value(&mut args, "--config")?)),
            "--print-config" => parsed.print_config = true,
            "--read-only" => parsed.read_only = true,
            other => return Err(unexpected(other)),
        }
    }
    let acts = match parsed.mode {
        Some(mode @ (Mode::Background | Mode::Drive)) => Some(mode),
        Some(Mode::DryRun) | None => None,
    };
    if let (true, Some(mode)) = (parsed.read_only, acts) {
        return Err(invalid(format!(
            "--read-only serves only the tools that change nothing, so it does not go with \
             --mode {}; leave --mode out",
            mode.as_str()
        )));
    }
    Ok(match desktop {
        _ if no_watch => Cli::McpNoWatch(desktop, parsed),
        Some(desktop) => Cli::McpOn(desktop, parsed),
        None => Cli::Mcp(parsed),
    })
}

fn doctor(mut args: impl Iterator<Item = String>) -> Result<Cli, Error> {
    let mut parsed = DoctorArgs::default();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => return Ok(Cli::Help),
            "--json" => parsed.json = true,
            "--config" => parsed.config = Some(PathBuf::from(value(&mut args, "--config")?)),
            other => return Err(unexpected(other)),
        }
    }
    Ok(Cli::Doctor(parsed))
}

/// The arguments of the listing `command`.
fn list(
    mut args: impl Iterator<Item = String>,
    command: fn(ListArgs) -> Cli,
) -> Result<Cli, Error> {
    let mut parsed = ListArgs::default();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => return Ok(Cli::Help),
            "--json" => parsed.json = true,
            "--config" => parsed.config = Some(PathBuf::from(value(&mut args, "--config")?)),
            other => return Err(unexpected(other)),
        }
    }
    Ok(command(parsed))
}

fn windows(mut args: impl Iterator<Item = String>) -> Result<Cli, Error> {
    let mut parsed = WindowsArgs::default();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => return Ok(Cli::Help),
            "--json" => parsed.json = true,
            "--config" => parsed.config = Some(PathBuf::from(value(&mut args, "--config")?)),
            other => return Err(unexpected(other)),
        }
    }
    Ok(Cli::Windows(parsed))
}

fn observe(mut args: impl Iterator<Item = String>) -> Result<Cli, Error> {
    let mut parsed = ObserveArgs::default();
    while let Some(arg) = args.next() {
        let option = arg.as_str();
        match option {
            "--help" | "-h" => return Ok(Cli::Help),
            "--json" => parsed.json = true,
            "--config" => parsed.config = Some(PathBuf::from(value(&mut args, option)?)),
            "--window" => {
                let handle = handle(&value(&mut args, option)?)?;
                pick(&mut parsed.pick, Pick::Handle(handle))?;
            }
            "--app" => pick(&mut parsed.pick, Pick::App(value(&mut args, option)?))?,
            "--title" => pick(&mut parsed.pick, Pick::Title(value(&mut args, option)?))?,
            "--interactive" => parsed.filter.interactive = true,
            "--within" => parsed.filter.subtree = Some(element(&value(&mut args, option)?)?),
            "--text" => parsed.filter.text = Some(value(&mut args, option)?),
            "--role" => parsed.filter.role = Some(role(&value(&mut args, option)?)?),
            "--screenshot" => parsed.screenshot = Some(PathBuf::from(value(&mut args, option)?)),
            other => return Err(unexpected(other)),
        }
    }
    Ok(Cli::Observe(parsed))
}

fn screenshot(mut args: impl Iterator<Item = String>) -> Result<Cli, Error> {
    let mut parsed = ScreenshotArgs::default();
    let mut out = None;
    while let Some(arg) = args.next() {
        let option = arg.as_str();
        match option {
            "--help" | "-h" => return Ok(Cli::Help),
            "--json" => parsed.json = true,
            "--config" => parsed.config = Some(PathBuf::from(value(&mut args, option)?)),
            "--out" => out = Some(PathBuf::from(value(&mut args, option)?)),
            "--window" => {
                let handle = handle(&value(&mut args, option)?)?;
                pick(&mut parsed.pick, Pick::Handle(handle))?;
            }
            "--app" => pick(&mut parsed.pick, Pick::App(value(&mut args, option)?))?,
            "--title" => pick(&mut parsed.pick, Pick::Title(value(&mut args, option)?))?,
            "--display" => parsed.display = Some(display(&value(&mut args, option)?)?),
            other => return Err(unexpected(other)),
        }
    }
    if parsed.display.is_some() && parsed.pick != Pick::Keyboard {
        return Err(invalid("give a window or --display, not both".to_owned()));
    }
    let missing = || invalid("screenshot needs --out <file.png>, the file to write".to_owned());
    parsed.out = out.ok_or_else(missing)?;
    Ok(Cli::Screenshot(parsed))
}

fn bench(mut args: impl Iterator<Item = String>) -> Result<Cli, Error> {
    let mut parsed = BenchArgs {
        runs: crate::bench::DEFAULT_RUNS,
        ..BenchArgs::default()
    };
    while let Some(arg) = args.next() {
        let option = arg.as_str();
        match option {
            "--help" | "-h" => return Ok(Cli::Help),
            "--json" => parsed.json = true,
            "--config" => parsed.config = Some(PathBuf::from(value(&mut args, option)?)),
            "--window" => {
                let handle = handle(&value(&mut args, option)?)?;
                pick(&mut parsed.pick, Pick::Handle(handle))?;
            }
            "--app" => pick(&mut parsed.pick, Pick::App(value(&mut args, option)?))?,
            "--title" => pick(&mut parsed.pick, Pick::Title(value(&mut args, option)?))?,
            "--runs" => parsed.runs = runs(&value(&mut args, option)?)?,
            other => return Err(unexpected(other)),
        }
    }
    Ok(Cli::Bench(parsed))
}

/// Records the window that was asked for. Asking twice is an error.
fn pick(current: &mut Pick, asked: Pick) -> Result<(), Error> {
    if *current != Pick::Keyboard {
        return Err(invalid(
            "give at most one of --window, --app and --title".to_owned(),
        ));
    }
    *current = asked;
    Ok(())
}

fn unexpected(arg: &str) -> Error {
    if arg.starts_with("--") {
        invalid(format!("unknown option `{arg}`"))
    } else {
        invalid(format!("unexpected argument `{arg}`"))
    }
}

fn value(args: &mut impl Iterator<Item = String>, option: &str) -> Result<String, Error> {
    args.next()
        .ok_or_else(|| invalid(format!("{option} needs a value")))
}

fn invalid(message: String) -> Error {
    Error::new(ErrorCode::InvalidArgs, message)
}
