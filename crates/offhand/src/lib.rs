//! The `offhand` command line, and in `inside` a session of its server for a
//! program that has offhand in itself, as the C library does.

mod act;
mod act_own;
mod act_point;
mod act_text;
mod agents;
mod allow;
mod apps;
mod args;
mod bench;
mod bench_line;
mod config_file;
mod displays;
mod doctor;
mod envelope;
mod help;
pub mod inside;
mod keys;
mod mcp;
mod observe;
mod replay;
mod run;
mod screenshot;
mod setup;
mod skill;
mod step_log;
mod this_os;
mod window_form;
mod windows;

mod history;
#[cfg(test)]
mod history_tests;

#[cfg(test)]
mod act_own_tests;
#[cfg(test)]
mod act_paused_tests;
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
mod agents_tests;
#[cfg(test)]
mod allow_tests;
#[cfg(test)]
mod apps_kept_tests;
#[cfg(test)]
mod apps_tests;
#[cfg(test)]
mod args_tests;
#[cfg(test)]
mod bench_line_tests;
#[cfg(test)]
mod bench_tests;
#[cfg(test)]
mod config_file_tests;
#[cfg(test)]
mod displays_tests;
#[cfg(test)]
mod doctor_tests;
#[cfg(test)]
mod help_tests;
#[cfg(test)]
mod inside_tests;
#[cfg(test)]
mod keys_tests;
#[cfg(test)]
mod observe_tests;
#[cfg(test)]
mod replay_tests;
#[cfg(test)]
mod run_tests;
#[cfg(test)]
mod screenshot_tests;
#[cfg(test)]
mod setup_tests;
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
use offhand_core::desktop::{Desktop, Desktops};
use offhand_core::error::Error;
use offhand_core::output;
use offhand_core::platform::Platform;

use crate::args::{ActArgs, Cli, McpArgs};
use crate::envelope::report;
#[cfg(test)]
use crate::help::HELP;

/// Runs the command line that this program was started with.
pub fn main() -> ExitCode {
    // Lossy, because `std::env::args` panics on an argument that is not Unicode.
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    // Only `run` prints a line of JSON for each step.
    let in_lines = args.first().is_some_and(|command| command == "run")
        && args.iter().any(|arg| arg == "--json-lines");
    // An argument error uses the envelope only for a command that prints
    // JSON, and only when it was asked to.
    let json_command = args
        .first()
        .filter(|command| {
            let command = command.as_str();
            matches!(
                command,
                "act"
                    | "agents"
                    | "allow"
                    | "apps"
                    | "bench"
                    | "displays"
                    | "doctor"
                    | "history"
                    | "key"
                    | "models"
                    | "observe"
                    | "replay"
                    | "run"
                    | "screenshot"
                    | "stop"
                    | "windows"
            )
        })
        .filter(|_| args.iter().any(|arg| arg == "--json"))
        .cloned();
    if args.is_empty() && setup::is_first_start() {
        return setup::first_start();
    }
    let command = args.first().cloned().unwrap_or_default();
    let cli = match args::parse(args.into_iter()) {
        Ok(cli) => cli,
        Err(error) => {
            if in_lines {
                _ = envelope::print(format_args!("{}\n", output::failure("run", &error)));
            } else if let Some(command) = json_command {
                _ = envelope::print(format_args!("{:#}\n", output::failure(&command, &error)));
            } else {
                eprintln!(
                    "{}\nRun `offhand help` for usage.",
                    envelope::failed(&error)
                );
            }
            return ExitCode::from(2);
        }
    };
    // Where an `act` or `mcp` line runs, and whether it is watched.
    let (desktop, no_watch) = cli.place();
    match cli {
        Cli::Help => envelope::show(help::of(&command)),
        Cli::Version => envelope::show(format_args!("offhand {}\n", env!("CARGO_PKG_VERSION"))),
        Cli::Act(args) | Cli::ActOn(_, args) | Cli::ActNoWatch(_, args) => {
            act(&args, desktop, no_watch)
        }
        Cli::Agents(args) => report("agents", args.json, agents::show(&args)),
        Cli::Allow(args) => {
            let result = this_os::can_hold().and_then(|()| {
                on_screen(args.config.as_deref(), |config, platform| {
                    allow::run(&args, config, platform, this_os::hold)
                })
            });
            report("allow", args.json, result)
        }
        Cli::Apps(args) => {
            let result = on_screen(args.config.as_deref(), |_, platform| apps::run(platform));
            report("apps", args.json, result)
        }
        Cli::Bench(args) => {
            let started = Instant::now();
            let result = on_screen(args.config.as_deref(), |config, platform| {
                bench::run(&args, config, platform, &mut || started.elapsed())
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
        Cli::History(args) => report("history", args.json, history::run(&args)),
        Cli::Key(args) => report("key", args.json, keys::run(&args)),
        Cli::Mcp(args) | Cli::McpOn(_, args) | Cli::McpNoWatch(_, args) => {
            serve(&args, desktop.map(Desktops::from), no_watch)
        }
        Cli::McpBoth(_, args) => serve(&args, Some(Desktops::Both), no_watch),
        Cli::Models(args) => {
            let result = run::models::ask(&args);
            // The endpoint was asked, so its JSON says `ok`; what it answered
            // decides how the command ends.
            let good = result.as_ref().is_ok_and(run::models::Found::good);
            let printed = report(
                "models",
                args.json,
                result.map(|found| (found.to_text(), found.to_json())),
            );
            if good { printed } else { ExitCode::FAILURE }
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
        Cli::Setup(args) => setup::command(&args),
        Cli::Skill => envelope::show(skill::SKILL),
        Cli::Stop(args) => report("stop", args.json, agents::halt(&args)),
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

/// `offhand mcp`, on what `--desktop` named, if it named anything, with
/// the watch window as for `act`, from its first `open` until it ends.
fn serve(args: &McpArgs, desktop: Option<Desktops>, no_watch: bool) -> ExitCode {
    match mcp::run(args, desktop, no_watch) {
        Ok(()) => ExitCode::SUCCESS,
        // Standard output is the protocol's, so the reason goes to a person.
        Err(error) => {
            eprintln!("{}", envelope::failed(&error));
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
