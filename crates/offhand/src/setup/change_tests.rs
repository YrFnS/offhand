//! The entry goes in and every other character stays.

use serde_json::{Value, json};

use super::change::{Change, json, toml};

fn added(before: &str, within: &[&str]) -> String {
    let entry = json!({ "command": "/bin/offhand" });
    let change = json(before, within, "offhand", &entry).expect("a change");
    let Change::Add { at, text } = &change else {
        panic!("it is there already");
    };
    let after = change.made(before);
    // Take the text out again, and it is the file of before.
    let mut back = after.clone();
    back.replace_range(*at..at + text.len(), "");
    assert_eq!(back, before);
    after
}

fn refused(before: &str) -> String {
    json(before, &["mcpServers"], "offhand", &json!({})).expect_err("no change")
}

#[test]
fn it_goes_first_among_the_servers_laid_out_as_they_are() {
    let before = "{\n    \"a\": [1, {\"mcpServers\": 2}],\n    \"mcpServers\": {\n        \
                  \"other\": {\"x\": \"}\\\"\"}\n    }\n}\n";
    assert_eq!(
        added(before, &["mcpServers"]),
        "{\n    \"a\": [1, {\"mcpServers\": 2}],\n    \"mcpServers\": {\n        \
         \"offhand\": {\n          \"command\": \"/bin/offhand\"\n        },\n        \
         \"other\": {\"x\": \"}\\\"\"}\n    }\n}\n"
    );
}

#[test]
fn objects_that_are_not_there_are_made() {
    assert_eq!(
        added("{}", &["mcp", "servers"]),
        "{\n  \"mcp\": {\n    \"servers\": {\n      \"offhand\": {\n        \"command\": \
         \"/bin/offhand\"\n      }\n    }\n  }\n}"
    );
    assert_eq!(
        added("{\n  \"mcp\": {}\n}", &["mcp", "servers"]),
        "{\n  \"mcp\": {\n    \"servers\": {\n      \"offhand\": {\n        \"command\": \
         \"/bin/offhand\"\n      }\n    }\n  }\n}"
    );
}

#[test]
fn a_file_on_one_line_stays_on_one_and_line_ends_are_kept() {
    assert_eq!(
        added(r#"{"mcpServers":{"b":1},"é":2}"#, &["mcpServers"]),
        r#"{"mcpServers":{"offhand": {"command":"/bin/offhand"},"b":1},"é":2}"#
    );
    let windows = added("{\r\n  \"a\": 1\r\n}\r\n", &["mcpServers"]);
    assert_eq!(
        windows.matches('\n').count(),
        windows.matches("\r\n").count()
    );
    assert!(windows.contains("\r\n    \"offhand\""), "{windows:?}");
    let open = added("{\n}\n", &["mcpServers"]);
    assert!(open.ends_with("  }\n}\n"), "{open:?}");
}

#[test]
fn an_entry_that_is_there_is_left() {
    let has = r#"{"mcpServers": {"offhand": {"command": "mine"}}}"#;
    let change = json(has, &["mcpServers"], "offhand", &Value::Null);
    assert_eq!(change, Ok(Change::Has));
    assert_eq!(Change::Has.made(has), has);
}

#[test]
fn a_file_that_is_not_as_expected_is_left_alone() {
    assert!(refused("{ // mine\n}").contains("not plain JSON"));
    assert!(refused("").contains("not plain JSON"));
    for odd in [
        "[]",
        "3",
        r#"{"mcpServers": []}"#,
        r#"{"mcpServers": null}"#,
    ] {
        assert!(refused(odd).contains("not laid out"), "{odd}");
    }
    // The first of the two is where the entry would go, and the second is
    // the one that counts.
    let twice = r#"{"mcpServers": {"a": 1}, "mcpServers": {"b": 2}}"#;
    assert!(refused(twice).contains("without another change"));
}

const BLOCK: &str = "[mcp_servers.offhand]\ncommand = \"/bin/offhand\"\nargs = [\"mcp\"]";

#[test]
fn a_table_goes_at_the_end_of_toml() {
    let add = |before: &str| {
        let change = toml(before, "mcp_servers", "offhand", BLOCK).expect("a change");
        change.made(before)
    };
    assert_eq!(add(""), format!("{BLOCK}\n"));
    let mine = "# mine\nmodel = \"x\"\n\n[mcp_servers.b]\ncommand = \"b\"";
    assert_eq!(add(mine), format!("{mine}\n\n{BLOCK}\n"));
    let windows = add("a = 1\r\n");
    assert_eq!(
        windows.matches('\n').count(),
        windows.matches("\r\n").count()
    );
}

#[test]
fn toml_that_has_it_or_has_no_place_for_it_is_left_alone() {
    let read = |before: &str| toml(before, "mcp_servers", "offhand", BLOCK);
    assert_eq!(read("mcp_servers.offhand.command = \"x\""), Ok(Change::Has));
    assert!(read("mcp_servers = { b = 1 }").is_err());
    assert!(read("mcp_servers = 3").is_err());
    let broken = read("key = \"secret").expect_err("not TOML");
    assert!(!broken.contains("secret"), "{broken}");
}
