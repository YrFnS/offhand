use offhand_core::config::Config;
use offhand_core::desktop::Desktops;
use offhand_core::modes::Mode;
use serde_json::{Value, json};

use super::print_config::{render, render_all, toml_string};
use crate::args::{Cli, McpArgs, parse};
use crate::test_desktop::golden;

// Each holds a backslash, a space and a quote.
const EXE: &str = r#"C:\Program Files\off "hand"\offhand.exe"#;
const CONFIG: &str = r#"C:\Users\a b\my "own".toml"#;

/// The heading and the entry of each harness, in the order printed.
fn parts(shown: &str) -> Vec<(&str, &str)> {
    let blocks: Vec<&str> = shown.trim_end().split("\n\n").collect();
    blocks.chunks(2).map(|pair| (pair[0], pair[1])).collect()
}

/// The command line a JSON entry starts: the executable, then its arguments.
fn json_line(heading: &str, entry: &str) -> Value {
    let file: Value = serde_json::from_str(entry).unwrap();
    if heading.starts_with("OpenCode") {
        let server = &file["mcp"]["servers"]["offhand"];
        assert_eq!(server["type"], "local");
        return server["command"].clone();
    }
    let server = &file["mcpServers"]["offhand"];
    assert_eq!(server["type"], "stdio", "{heading}");
    let mut line = vec![server["command"].clone()];
    line.extend(server["args"].as_array().unwrap().iter().cloned());
    Value::from(line)
}

#[test]
fn the_output_is_frozen() {
    let shown = render(
        r"C:\Program Files\offhand\offhand.exe",
        false,
        Some(Mode::Background),
        Some(r"C:\Users\me\offhand.toml"),
    );
    assert_eq!(shown, golden("mcp_print_config.txt"));
}

#[test]
fn the_output_of_a_read_only_server_is_frozen() {
    let shown = render(
        r"C:\Program Files\offhand\offhand.exe",
        true,
        None,
        Some(r"C:\Users\me\offhand.toml"),
    );
    assert_eq!(shown, golden("mcp_print_config_read_only.txt"));
}

#[test]
fn every_entry_carries_read_only_right_after_the_command() {
    let shown = render("offhand", true, Some(Mode::DryRun), None);
    let expected = json!(["offhand", "mcp", "--read-only", "--mode", "dry-run"]);
    for (heading, entry) in parts(&shown) {
        if heading.starts_with("Codex") {
            assert!(entry.ends_with("args = [\"mcp\", \"--read-only\", \"--mode\", \"dry-run\"]"));
        } else {
            assert_eq!(json_line(heading, entry), expected, "{heading}");
        }
    }
}

#[test]
fn each_harness_is_named_once_in_a_fixed_order() {
    let shown = render("offhand", false, None, None);
    let names: Vec<&str> = parts(&shown)
        .iter()
        .map(|(heading, _)| heading.split(':').next().unwrap())
        .collect();
    assert_eq!(names, ["Claude Code", "Codex", "Cursor", "OpenCode"]);
}

#[test]
fn the_entry_carries_the_mode_and_config_only_when_given() {
    for (mode, config, expected) in [
        (None, None, json!(["offhand", "mcp"])),
        (
            Some(Mode::DryRun),
            None,
            json!(["offhand", "mcp", "--mode", "dry-run"]),
        ),
        (
            None,
            Some("/etc/o.toml"),
            json!(["offhand", "mcp", "--config", "/etc/o.toml"]),
        ),
    ] {
        let shown = render("offhand", false, mode, config);
        for (heading, entry) in parts(&shown) {
            if !heading.starts_with("Codex") {
                assert_eq!(json_line(heading, entry), expected, "{heading}");
            }
        }
    }
    let shown = render("offhand", false, None, None);
    assert!(shown.contains("\ncommand = \"offhand\"\nargs = [\"mcp\"]\n"));
}

#[test]
fn the_entry_of_a_server_on_both_desktops_starts_one() {
    for mode in [
        None,
        Some(Mode::Background),
        Some(Mode::Auto),
        Some(Mode::Drive),
    ] {
        let run = (mode, Some(Desktops::Both));
        let shown = render_all("offhand", false, run, false, None);
        let (heading, entry) = parts(&shown)[0];
        let line = json_line(heading, entry);
        let args = line.as_array().unwrap()[1..].iter();
        let started = parse(args.map(|arg| arg.as_str().unwrap().to_owned()));
        let args = McpArgs {
            mode,
            ..McpArgs::default()
        };
        assert_eq!(started, Ok(Cli::McpBoth(false, args)));
        assert_eq!(shown.matches("\"both\"").count(), 4, "{shown}");
    }
}

#[test]
fn a_path_with_a_backslash_a_space_and_a_quote_stays_valid_json() {
    let shown = render(EXE, false, Some(Mode::Drive), Some(CONFIG));
    let expected = json!([EXE, "mcp", "--mode", "drive", "--config", CONFIG]);
    let mut checked = 0;
    for (heading, entry) in parts(&shown) {
        if !heading.starts_with("Codex") {
            assert_eq!(json_line(heading, entry), expected, "{heading}");
            checked += 1;
        }
    }
    assert_eq!(checked, 3);
}

// This crate has no TOML parser of its own, so the two tests below borrow
// the one behind the config file.

/// The config reader refuses a table it does not know by its name, which
/// it can only do once the whole text has parsed as TOML.
#[test]
fn the_codex_entry_parses_as_toml() {
    let shown = render(EXE, false, Some(Mode::Drive), Some(CONFIG));
    let (_, entry) = parts(&shown)[1];
    assert!(entry.starts_with("[mcp_servers.offhand]\n"));
    let error = Config::from_toml(entry).unwrap_err();
    assert!(
        error.message.contains("unknown field `mcp_servers`"),
        "{}",
        error.message
    );
    // A string that ends early is a different error.
    let broken = entry.replace("\\\"", "\"");
    let error = Config::from_toml(&broken).unwrap_err();
    assert!(
        !error.message.contains("unknown field"),
        "{}",
        error.message
    );
}

#[test]
fn a_toml_string_reads_back_as_the_text_it_was_made_from() {
    let texts = [
        EXE,
        CONFIG,
        "tab\there, line\nbreak, bell\u{7}, delete\u{7f}",
        "مجلد/ملف 'single' #hash",
    ];
    let written: Vec<String> = texts.iter().map(|text| toml_string(text)).collect();
    let file = format!("[safety]\nrisk_words = [{}]", written.join(", "));
    let config = Config::from_toml(&file).unwrap();
    assert_eq!(config.safety.risk_words, texts);
}
