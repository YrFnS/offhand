//! `offhand mcp --http`.

use crate::args::{Cli, parse};

fn port(args: &[&str]) -> Result<Option<u16>, String> {
    let args = ["mcp"].iter().chain(args).map(|arg| (*arg).to_owned());
    let parsed = parse(args).map_err(|error| error.message)?;
    let (Cli::Mcp(args) | Cli::McpNoWatch(_, args)) = parsed else {
        panic!("{parsed:?}");
    };
    Ok(args.http)
}

#[test]
fn a_port_is_a_number_and_none_means_standard_input() {
    assert_eq!(port(&[]), Ok(None));
    assert_eq!(port(&["--http", "7878"]), Ok(Some(7878)));
    assert_eq!(port(&["--http", "0", "--no-watch"]), Ok(Some(0)));
    for bad in ["", "+80", "65536", "localhost:80", "-1"] {
        let said = port(&["--http", bad]).unwrap_err();
        assert!(said.contains("--http needs a port"), "{bad}: {said}");
    }
    assert!(port(&["--http"]).is_err());
}

#[test]
fn the_entries_for_a_harness_start_a_server_over_standard_input() {
    let said = port(&["--print-config", "--http", "7878"]).unwrap_err();
    assert!(said.contains("--print-config"), "{said}");
}
