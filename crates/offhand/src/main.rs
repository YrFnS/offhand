//! The `offhand` command line.

mod act;
mod act_own;
mod apps;
mod args;
mod bench;
mod config_file;
mod displays;
mod doctor;
mod envelope;
mod mcp;
mod observe;
mod replay;
mod run;
mod screenshot;
mod skill;
mod step_log;
mod this_os;
mod window_form;
mod windows;

#[cfg(test)]
mod act_own_tests;
#[cfg(test)]
mod act_point_tests;
#[cfg(test)]
mod act_screen_tests;
#[cfg(test)]
mod act_stdin_tests;
#[cfg(test)]
mod act_tests;
#[cfg(test)]
mod act_window_tests;
#[cfg(test)]
mod apps_tests;
#[cfg(test)]
mod args_tests;
#[cfg(test)]
mod bench_tests;
#[cfg(test)]
mod config_file_tests;
#[cfg(test)]
mod displays_tests;
#[cfg(test)]
mod doctor_tests;
#[cfg(test)]
mod observe_tests;
#[cfg(test)]
mod replay_tests;
#[cfg(test)]
mod run_tests;
#[cfg(test)]
mod screenshot_tests;
#[cfg(test)]
mod skill_tests;
#[cfg(test)]
mod step_log_tests;
#[cfg(test)]
mod test_desktop;
#[cfg(all(test, windows))]
mod this_os_tests;
#[cfg(test)]
mod windows_tests;

use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use offhand_core::config::Config;
use offhand_core::desktop::Desktop;
use offhand_core::error::Error;
use offhand_core::output;
use offhand_core::platform::Platform;
use offhand_core::text::printable;

use crate::args::{ActArgs, Cli, McpArgs};
use crate::envelope::report;

const HELP: &str = "\
offhand: let an AI agent use your computer while you keep using it

Usage:
  offhand apps [options]            List the running apps that have a window
  offhand displays [options]        List the displays
  offhand windows [options]         List the open windows: handle, app, title
  offhand observe [options]         Print the elements of one window
  offhand screenshot [options]      Save a picture of one window or one display as a PNG
                                    file, and print where its pixels are on screen
  offhand act [options] [LINE]...   Run command lines, one command per LINE
  offhand run [options] TASK        Work on TASK in one window with offhand's own loop:
                                    look, ask a model, run the lines it answers with
  offhand replay [options] FILE     Print how long each step of each run in FILE took, a
                                    log run writes while timing.log is on. It reads FILE
                                    alone and acts on nothing; --json is its one option
  offhand mcp [options]             Serve observe, act, status, stop, resume and unpause
                                    to an agent as MCP tools, on standard input and output
  offhand bench [options]           Time how long one window takes to list, read and
                                    capture, and print the size of its snapshot
  offhand doctor [options]          Check that offhand can work on this computer, and
                                    say what to do about each thing that is wrong
  offhand skill                     Print the skill file that teaches an agent to use
                                    offhand, as Markdown. It takes no option
  offhand help                      Show this text
  offhand version                   Show the version

Options for every command:
  --config <path>                    Use this config file
  --json                             Print one JSON object instead of text (not for mcp)

Options for observe:
  --window <handle>                  Read the window with this handle
  --app <name>                       Read the window of this app: its whole name, any case
  --title <text>                     Read the window whose title contains this text, any case
                                     Give at most one of the three. With none, observe
                                     reads the window that has the keyboard
                                     The first line it prints is `snapshot` and a mark
                                     of what it read, which act --snapshot takes
  --interactive                      Print only the elements that accept a command
  --within <#id>                     Print only this element and what is inside it
  --text <text>                      Print only the elements whose name or value contains this text
  --role <word>                      Print only the elements with this role, such as button or field
  --screenshot <file.png>            Also write a picture of the window to this file, in place
                                     of any file of that name, and print `image`, `screen`
                                     and `scale` under the elements, as screenshot does. When
                                     no picture is written, the last line starts `no picture`
                                     (`no_picture` in JSON) and the command ends with 1

Options for screenshot:
  --out <file.png>                   Write the picture to this file, in place of any file
                                     of that name. Always needed
  --window, --app, --title           Choose the window as for observe. With none of them and
                                     no --display, the window that has the keyboard
  --display <number>                 Capture a whole display in place of a window: 1 is the
                                     main display, the others follow from left to right
                                     A picture whose longer side has more pixels than
                                     screenshot.side_pixels in the config (1568 unless set)
                                     is scaled down. Under the window or display it prints
                                     `image`, the picture's size in pixels; `screen`, the
                                     place it shows, in screen points; and `scale`, the
                                     points one pixel covers, across and down. The pixel x,y
                                     of the picture starts at the screen point
                                     screen x + x * scale, screen y + y * scale

Options for bench:
  --window, --app, --title           Choose the window as for observe. With none of them,
                                     the window that has the keyboard
  --runs <count>                     Measure each step this many times (default: 5)
                                     It prints the fastest, the median and the slowest time
                                     of each step, in milliseconds: `windows` lists the open
                                     windows, `snapshot` reads the window's elements, `text`
                                     builds the text observe prints, `element` reads one
                                     element again as is done just before an action, and
                                     `capture` takes the window's picture and keeps none.
                                     It acts on nothing and writes no file

Options for act:
  --mode <dry-run|background|drive>  How to act (default: from the config, else dry-run)
                                     `window move X,Y`, `window resize WxH`, `window minimize`,
                                     `window maximize` and `window restore` run in drive, and
                                     in background on the agent's own desktop; `window front`
                                     runs in drive only
  --stdin                            Read command lines from standard input
  --window, --app, --title           Choose the window as for observe. background and drive
                                     need one of them; a dry run reads no window
  --snapshot <mark>                  The mark observe printed for that window. background and
                                     drive need it: #ids are the ones that observe printed,
                                     and when the window's elements have changed since, no
                                     line runs and the answer is stale_ref: observe again
                                     A point, as in `move 640,400`, is a pixel of the picture
                                     the MCP server's observe returned. This command sends no
                                     picture, so background and drive refuse a point here
                                     The command ends with 1 when a line stopped the batch
  --desktop <person|own>             Where background mode works (default: default_desktop
                                     in the config, else person): on the person's desktop, or
                                     on the agent's own, which their screen never shows. The
                                     agent's own is made for this run, empty, and ends with
                                     it, and so do the apps on it. So the first lines `open`
                                     an app, --app or --title names its window for the lines
                                     after them, and --window and --snapshot are refused.
                                     Nothing holds the keyboard there: `focus #N` names the
                                     text field that the `type` and `key` lines after it go
                                     to, and only while the watch window shows that desktop.
                                     Refused with --mode drive; a dry run takes no notice
  --no-watch                         Do not show the agent's own desktop to the person. A run
                                     there shows it for as long as it lasts, in a small watch
                                     window in a corner of their main display. That window
                                     is never the active one, lets every click through to
                                     what is under it, and is in no picture and no list of
                                     windows offhand gives. The [watch] table of the config
                                     sets it: show, corner, side_pixels, refresh_millis, on_top

Options for run:
  --script <file>                    Take the model's replies from this file, one for each
                                     turn, with a line `---` between two: command lines, or
                                     the one line `done \"...\"` or `fail \"...\"`. Without
                                     it the model is what the [harness] table of the config
                                     names (name, model, base_url, key_env, reply_millis,
                                     standby): a CLI harness, a program on this computer, or
                                     with the name `openai-compatible` the HTTP endpoint at
                                     base_url, whose key is in the variable key_env names,
                                     one that begins with OFFHAND_. The task and the window's
                                     text go to it. With neither, run says no model is set up
  --mode, --desktop                  As for act. A dry run, the default, reads the window and
                                     judges every line of every reply, and does nothing
  --window, --app, --title           The window the task is about: background and drive need
                                     one on the person's desktop. On the agent's own, an
                                     `open` line of the model's brings it. The [run] table of
                                     the config bounds a task; 0 is for a task that was done
                                     With timing.log on, each step's times are appended to
                                     timing.file: no text of the screen, model or lines

Options for mcp:
  --mode <dry-run|background|drive>  How the server's one session acts, for its whole life
                                     (default: from the config, else dry-run). The first
                                     window its observe tool chooses is its window for good
  --desktop <person|own>             Where a background session works, as for act. The agent's
                                     own desktop lasts as long as the server: act opens an
                                     app there with snapshot 0, then observe takes its window
                                     by `app` or `title`. What background mode cannot do
                                     there is needs_drive, and drive mode does not go there
  --no-watch                         Do not show the agent's own desktop to the person, as
                                     for act. The watch window comes with the first open and
                                     lasts as long as the server: status says if it is there
  --read-only                        Serve observe and status only, the tools that change
                                     nothing; the session is a dry run. Refused with
                                     --mode background and --mode drive
  --print-config                     Print the entry that starts this server, for Claude
                                     Code, Codex, Cursor and OpenCode, ready to paste into
                                     the harness's config file, and start no server. A
                                     --mode, --desktop, --no-watch, --config or --read-only
                                     given with it goes into the entry

apps prints one line for each running app that has a window: its name in quotes, which
is the name --app takes; `pid`, the id of its process; and `windows`, how many windows it
has. Two processes of one program are two lines. displays prints one line for each
display: the number --display takes; the place of its top left corner and its size, in
screen points; `scale`, how large things are drawn on it; and `primary` for the main one.
Both read the screen, on Windows only in this build.

In this build, windows, observe, screenshot, bench, mcp, run and act in background or drive
mode read the screen, on Windows only. A dry run of act reads no screen anywhere: it
shows what would happen and does nothing.

doctor changes nothing on the computer and reads no window. It prints one line
per check, each ok, problem or unknown, with what to do under each one that is
not ok, and ends with 1 when a check is a problem.
";

fn main() -> ExitCode {
    // Lossy, because `std::env::args` panics on an argument that is not Unicode.
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    // An argument error uses the envelope only for a command that prints
    // JSON, and only when it was asked to.
    let json_command = args
        .first()
        .filter(|command| {
            let command = command.as_str();
            matches!(
                command,
                "act"
                    | "apps"
                    | "bench"
                    | "displays"
                    | "doctor"
                    | "observe"
                    | "replay"
                    | "run"
                    | "screenshot"
                    | "windows"
            )
        })
        .filter(|_| args.iter().any(|arg| arg == "--json"))
        .cloned();
    let cli = match args::parse(args.into_iter()) {
        Ok(cli) => cli,
        Err(error) => {
            if let Some(command) = json_command {
                _ = envelope::print(format_args!("{:#}\n", output::failure(&command, &error)));
            } else {
                eprintln!(
                    "offhand: {}\nRun `offhand help` for usage.",
                    printable(&error.message)
                );
            }
            return ExitCode::from(2);
        }
    };
    // Where an `act` or `mcp` line runs, and whether it is watched.
    let (desktop, no_watch) = cli.place();
    match cli {
        Cli::Help => envelope::show(HELP),
        Cli::Version => envelope::show(format_args!("offhand {}\n", env!("CARGO_PKG_VERSION"))),
        Cli::Act(args) | Cli::ActOn(_, args) | Cli::ActNoWatch(_, args) => {
            act(&args, desktop, no_watch)
        }
        Cli::Apps(args) => {
            let result = on_screen(args.config.as_deref(), |_, platform| apps::run(platform));
            report("apps", args.json, result)
        }
        Cli::Bench(args) => {
            let started = Instant::now();
            let result = on_screen(args.config.as_deref(), |config, platform| {
                bench::run(&args, &config.limits, platform, &mut || started.elapsed())
            });
            report("bench", args.json, result)
        }
        Cli::Displays(args) => {
            let result = on_screen(args.config.as_deref(), |_, platform| {
                displays::run(platform)
            });
            report("displays", args.json, result)
        }
        Cli::Doctor(args) => {
            let found = doctor::run(&args);
            let printed = report("doctor", args.json, Ok((found.to_text(), found.to_json())));
            // The command ran, so its JSON says `ok`; what it found decides
            // how it ends.
            if found.problems() == 0 {
                printed
            } else {
                ExitCode::FAILURE
            }
        }
        Cli::Mcp(args) | Cli::McpOn(_, args) | Cli::McpNoWatch(_, args) => {
            serve(&args, desktop, no_watch)
        }
        Cli::Observe(args) => {
            let result = on_screen(args.config.as_deref(), |config, platform| {
                observe::run(&args, config, platform)
            });
            // The window was read, so its JSON says `ok`; a picture that was
            // asked for and not written decides how the command ends.
            let code = result.as_ref().ok().map(observe::Observed::exit_code);
            let printed = report(
                "observe",
                args.json,
                result.map(|seen| (seen.text, seen.data)),
            );
            code.map_or(printed, ExitCode::from)
        }
        Cli::Replay(args) => report("replay", args.json, replay::run(&args)),
        Cli::Run(args) => run::command(&args),
        Cli::Screenshot(args) => {
            let result = on_screen(args.config.as_deref(), |config, platform| {
                screenshot::run(&args, config, platform)
            });
            report("screenshot", args.json, result)
        }
        Cli::Skill => envelope::show(skill::SKILL),
        Cli::Windows(args) => {
            let result = on_screen(args.config.as_deref(), |config, platform| {
                windows::run(&config.limits, platform)
            });
            report("windows", args.json, result)
        }
    }
}

/// `offhand act`, on the desktop `--desktop` named, if it named one. On
/// the agent's own the person is shown that desktop for as long as the run
/// lasts, unless `no_watch` or the config says not to.
fn act(args: &ActArgs, desktop: Option<Desktop>, no_watch: bool) -> ExitCode {
    let stdin = &mut std::io::stdin().lock();
    let (result, stopped) = act_own::run_watched(args, desktop, stdin, |config, desktop| {
        this_os::watched(config, desktop, no_watch)
    });
    let printed = report("act", args.json, result);
    // The batch started, so its JSON says `ok`; a line that stopped
    // it decides how the command ends.
    if stopped { ExitCode::FAILURE } else { printed }
}

/// `offhand mcp`, on the desktop `--desktop` named, if it named one, with
/// the watch window as for `act`, from its first `open` until it ends.
fn serve(args: &McpArgs, desktop: Option<Desktop>, no_watch: bool) -> ExitCode {
    match mcp::run(args, desktop, no_watch) {
        Ok(()) => ExitCode::SUCCESS,
        // Standard output is the protocol's, so the reason goes to a person.
        Err(error) => {
            eprintln!("offhand: {}", printable(&error.message));
            ExitCode::FAILURE
        }
    }
}

/// Runs a command that reads the screen: loads the config, then the
/// platform for this OS.
fn on_screen<T>(
    config: Option<&Path>,
    run: impl FnOnce(&Config, &mut dyn Platform) -> Result<T, Error>,
) -> Result<T, Error> {
    let config = config_file::load(config)?;
    let mut platform = this_os::platform(&config, Desktop::Person)?;
    run(&config, platform.as_mut())
}
