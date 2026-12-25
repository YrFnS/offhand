//! What the error of a config file that is no valid TOML says of the place.

use super::Config;

fn error(text: &str) -> String {
    Config::from_toml(text).expect_err(text).message
}

#[test]
fn the_error_of_a_file_is_one_line_that_names_the_place() {
    assert_eq!(
        error("x = = 1\n"),
        "line 1, column 5, at `x = = 1`: extra `=`, expected nothing"
    );
    let wrong_type = "# a\n[limits]\n  request_millis = \"é\"\r\nbatch_lines = 3\n";
    assert_eq!(
        error(wrong_type),
        "line 3, column 20, at `request_millis = \"é\"`: invalid type: string \"é\", expected u32"
    );
    let long = format!("defualt_mode = \"{}\"", "x".repeat(200));
    let said = error(&long);
    assert!(said.starts_with("line 1, column 1, at `defualt_mode = \"xxx"));
    assert!(said.contains("x…`: unknown field `defualt_mode`"), "{said}");
    for text in [
        "a",
        "a = ",
        "[",
        "\"",
        "a = \"\n",
        "a = '''\nb",
        "\n\n[a]\n[a]",
        "ü = \n",
        "a = 1\na = 2",
    ] {
        let said = error(text);
        assert!(
            said.starts_with("line ") && !said.contains(['\n', '\r']),
            "{said}"
        );
    }
}
