//! The `[own_desktop]` settings are a contract: their names, defaults and
//! what a file may not write there.

use offhand_core::config::Config;
use offhand_core::error::ErrorCode;

#[test]
fn only_paint_is_named_unless_a_file_says_otherwise_and_the_golden_file_names_the_key() {
    let config = Config::from_toml("").expect("an empty config is valid");
    assert_eq!(config.own_desktop.packaged_apps, ["Microsoft.Paint"]);
    let golden = include_str!("golden/defaults.toml");
    let golden: toml::Table = golden.parse().expect("the golden defaults are TOML");
    let named = golden.get("own_desktop").and_then(toml::Value::as_table);
    assert_eq!(named.map(toml::Table::len), Some(3));
}

#[test]
fn the_screen_has_a_size_that_a_file_can_change_within_bounds() {
    let read = |text: &str| Config::from_toml(&format!("[own_desktop]\n{text}"));
    let own = Config::default().own_desktop;
    assert_eq!((own.screen_width, own.screen_height), (1280, 800));
    let own = read("screen_width = 4096\nscreen_height = 480");
    let own = own.expect("a valid config").own_desktop;
    assert_eq!((own.screen_width, own.screen_height), (4096, 480));
    for (name, value) in [("screen_width", 479), ("screen_height", 4097)] {
        let error = read(&format!("{name} = {value}")).expect_err(name);
        assert_eq!(error.code, ErrorCode::InvalidConfig);
        let said = format!("own_desktop.{name} must be at least 480 and at most 4096");
        assert_eq!(error.message, said);
    }
}

#[test]
fn a_file_names_packages_of_its_own_or_none() {
    let read = |names: &str| {
        let text = format!("[own_desktop]\npackaged_apps = {names}");
        let config = Config::from_toml(&text).expect("a valid config");
        config.own_desktop.packaged_apps
    };
    let own = ["Some-One.Drawing2", "microsoft.paint"];
    assert_eq!(read("['Some-One.Drawing2', 'microsoft.paint']"), own);
    assert!(read("[]").is_empty());
}

#[test]
fn what_no_package_is_called_is_refused_by_the_settings_name() {
    for name in [
        "",
        " ",
        "Microsoft Paint",
        "Microsoft.Paint_8wekyb3d8bbwe",
        "Microsoft.*",
        r"C:\\Paint",
    ] {
        let text = format!("[own_desktop]\npackaged_apps = ['Microsoft.Paint', '{name}']");
        let error = Config::from_toml(&text).expect_err(&text);
        assert_eq!(error.code, ErrorCode::InvalidConfig, "{text}");
        let said = error.message;
        assert!(said.contains("own_desktop.packaged_apps"), "{said}");
        assert!(said.contains("Get-AppxPackage"), "{said}");
    }
    for text in [
        "[own_desktop]\npackaged_apps = 'Microsoft.Paint'",
        "[own_desktop]\npackaged = []",
    ] {
        let error = Config::from_toml(text).expect_err("not a setting");
        assert_eq!(error.code, ErrorCode::InvalidConfig, "{text}");
    }
}
