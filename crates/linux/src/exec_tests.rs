use crate::desktop_entry::unescape;
use crate::exec::{Fill, Takes, expand, split, taken};

/// The arguments `line`, as it stands in a `.desktop` file, gives with
/// `given` as its file or address.
fn args(line: &str, given: Option<&str>) -> Vec<String> {
    let words = split(&unescape(line)).expect(line);
    let fill = Fill {
        given,
        name: "Text Editor",
        icon: Some("editor-icon"),
        location: "/usr/share/applications/editor.desktop",
    };
    expand(&words, &fill)
}

fn refused(line: &str) -> String {
    split(&unescape(line)).expect_err(line)
}

#[test]
fn arguments_are_parted_by_spaces_and_kept_whole_in_quotes() {
    assert_eq!(
        args("editor  --new-window\t-x", None),
        ["editor", "--new-window", "-x"]
    );
    assert_eq!(
        args(r#""/opt/My App/app" "two words" "" end"#, None),
        ["/opt/My App/app", "two words", "", "end"]
    );
    assert_eq!(
        args(r#"app pre"fix and"post"#, None),
        ["app", "prefix andpost"]
    );
}

#[test]
fn quoted_escapes_come_after_the_string_escapes() {
    // In the file, `\\\\` is one `\` once both escapes are undone, and
    // `\\$` is a `$`.
    assert_eq!(
        args(r#"app "a \"q\" \\$HOME \\` \\\\ b""#, None),
        ["app", r#"a "q" $HOME ` \ b"#]
    );
    assert_eq!(args(r"app\sname arg", None), ["app", "name", "arg"]);
}

#[test]
fn file_and_address_codes_take_what_is_given_as_one_argument() {
    let folder = "/home/sam/My Files; rm -rf ~";
    assert_eq!(args("files %f", Some(folder)), ["files", folder]);
    assert_eq!(
        args("files %F --end", Some(folder)),
        ["files", folder, "--end"]
    );
    let address = "https://example.com/a?b=c&d=$(e)";
    assert_eq!(args("browser %u", Some(address)), ["browser", address]);
    assert_eq!(
        args("browser --url=%u", Some(address)),
        ["browser", &format!("--url={address}")]
    );
    assert_eq!(args("browser %U", Some(address)), ["browser", address]);
    // Nothing given: the argument that held the code goes.
    assert_eq!(args("browser --url=%u --x", None), ["browser", "--x"]);
    assert_eq!(args("browser %U", None), ["browser"]);
}

#[test]
fn name_icon_location_and_percent_codes_are_filled() {
    assert_eq!(
        args("app %i --class=%c %k 100%% \"50%%\"", None),
        [
            "app",
            "--icon",
            "editor-icon",
            "--class=Text Editor",
            "/usr/share/applications/editor.desktop",
            "100%",
            "50%"
        ]
    );
    // Deprecated codes are dropped, and an argument of them alone too.
    assert_eq!(args("app %d %m x%Ny", None), ["app", "xy"]);
}

#[test]
fn the_icon_code_gives_nothing_without_an_icon() {
    let words = split("app %i --go").unwrap();
    let fill = Fill {
        name: "App",
        ..Fill::default()
    };
    assert_eq!(expand(&words, &fill), ["app", "--go"]);
}

#[test]
fn what_a_line_takes_is_read_from_its_code() {
    let takes = |line: &str| taken(&split(line).unwrap());
    assert_eq!(takes("app %f"), Some(Takes::Files));
    assert_eq!(takes("app %F"), Some(Takes::Files));
    assert_eq!(takes("app --u=%u"), Some(Takes::Addresses));
    assert_eq!(takes("app %U"), Some(Takes::Addresses));
    assert_eq!(takes("app %i %c"), None);
}

#[test]
fn a_line_that_needs_a_shell_or_breaks_the_rules_is_refused() {
    for line in [
        "app; rm x",
        "app | cat",
        "app > out",
        "app $HOME",
        "~/bin/app",
        "app 'single'",
        "app `x`",
        "app *",
        r"app plain\\sslash",
        r#"app "unclosed"#,
        r#"app "a `b`""#,
        r#"app "a $b""#,
        r#"app "\\q""#,
        r#"app "%f""#,
        "app %x",
        "app %",
        "app --x=%F",
        "app %Fx",
        "app %f %u",
        "app %F %U",
        "%f",
        r#""" app"#,
        "",
        "   ",
    ] {
        refused(line);
    }
    assert!(refused("app %x").contains("%x"), "{}", refused("app %x"));
}
