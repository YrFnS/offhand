//! The arguments of `offhand setup`.

use std::path::PathBuf;

use offhand_core::modes::Mode;

use super::{Cli, SetupArgs, parse};

fn read(args: &[&str]) -> Result<Cli, String> {
    parse(args.iter().map(|arg| (*arg).to_owned())).map_err(|error| error.message)
}

#[test]
fn it_takes_a_mode_and_a_config_file_and_no_yes() {
    assert_eq!(read(&["setup"]), Ok(Cli::Setup(SetupArgs::default())));
    let args = SetupArgs {
        mode: Some(Mode::Auto),
        config: Some(PathBuf::from("a.toml")),
    };
    let line = ["setup", "--mode", "auto", "--config", "a.toml"];
    assert_eq!(read(&line), Ok(Cli::Setup(args)));
    // The answer is the person's, so no option gives it, and the text is for
    // them.
    for option in ["--yes", "--json"] {
        let refused = read(&["setup", option]);
        assert_eq!(refused, Err(format!("unknown option `{option}`")));
    }
    // Bare `offhand` is the help here: `main` looks for the first start.
    assert_eq!(read(&[]), Ok(Cli::Help));
}
