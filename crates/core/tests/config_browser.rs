//! The `[browser]` settings are a contract: their names, defaults and what
//! a file may not ask for, and which folder may hold the browser's profile.

use std::fs;
use std::path::{Path, PathBuf};

use offhand_core::config::{
    Browser, Config, MARK, PROFILE_CHARS, PROFILE_FLAG, SHOWN, SIGNED_OUT, own_folder,
};
use offhand_core::error::ErrorCode;

/// A new, empty folder for one test, in the system's temporary folder,
/// removed when the test ends.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

impl std::ops::Deref for Scratch {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

fn scratch(name: &str) -> Scratch {
    let folder = format!("offhand-config-browser-{}-{name}", std::process::id());
    let folder = std::env::temp_dir().join(folder);
    _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("the temporary folder is made");
    Scratch(folder)
}

fn refused(text: &str) -> String {
    let error = Config::from_toml(text).expect_err(text);
    assert_eq!(error.code, ErrorCode::InvalidConfig, "{text}");
    error.message
}

#[test]
fn the_defaults_keep_a_profile_of_offhands_own_and_the_golden_file_names_each_key() {
    let config = Config::from_toml("").expect("an empty config is valid");
    let browser = Browser {
        apps: ["Microsoft Edge", "Google Chrome", "Brave"]
            .map(str::to_owned)
            .to_vec(),
        profile: PathBuf::from("browser"),
        max_profiles: 8,
        keep_profile: true,
        flags: Vec::new(),
    };
    assert_eq!(config.browser, browser);
    let golden = include_str!("golden/defaults.toml");
    let golden: toml::Table = golden.parse().expect("the golden defaults are TOML");
    let named = golden.get("browser").and_then(toml::Value::as_table);
    assert_eq!(named.map(toml::Table::len), Some(5));
}

#[test]
fn a_file_names_the_browser_its_folder_and_flags_of_its_own() {
    let text = "[browser]\napps = ['Google Chrome']\nprofile = 'D:/agent/profile'\n\
                keep_profile = false\nflags = ['--lang=en-US', '--force-dark-mode']";
    let browser = Config::from_toml(text).expect("a valid config").browser;
    assert_eq!(browser.apps, ["Google Chrome"]);
    assert_eq!(browser.profile, PathBuf::from("D:/agent/profile"));
    assert!(!browser.keep_profile);
    // offhand's own flags come first and are there whatever the file says.
    let flags: Vec<&str> = browser.flags().collect();
    assert_eq!(flags[..SIGNED_OUT.len()], SIGNED_OUT);
    assert_eq!(
        flags[SIGNED_OUT.len()..],
        ["--lang=en-US", "--force-dark-mode"]
    );
    // No browser at all is a setting too.
    let none = Config::from_toml("[browser]\napps = []").expect("a valid config");
    assert!(none.browser.apps.is_empty());
    let own: Vec<&str> = none.browser.flags().collect();
    assert_eq!(own, SIGNED_OUT);
}

#[test]
fn the_browser_is_told_once_which_features_are_off_and_occlusion_is_one() {
    let text = "[browser]\nflags = ['--lang=en-US', '--start-maximized']";
    let browser = Config::from_toml(text).expect("a valid config").browser;
    // A browser reads the last `--disable-features` only, so one carries all.
    let off: Vec<&str> = browser
        .flags()
        .filter_map(|flag| flag.strip_prefix("--disable-features="))
        .collect();
    assert_eq!(
        off,
        ["msImplicitSignin,msEdgeOnRampImport,CalculateNativeWinOcclusion,msEdgeTranslate"]
    );
    // And a file cannot add a second one.
    let second = "[browser]\nflags = ['--disable-features=Translate']";
    assert!(Config::from_toml(second).is_err());
}

#[test]
fn a_name_or_a_folder_that_names_nothing_is_refused_by_name() {
    let said = refused("[browser]\napps = ['Microsoft Edge', ' ']");
    assert_eq!(said, "browser.apps holds a name that is empty");
    for profile in ["", "..", "../Edge/User Data", "browser/../../x"] {
        let said = refused(&format!("[browser]\nprofile = '{profile}'"));
        let wanted = "browser.profile must name a folder, with no `..` in its path";
        assert_eq!(said, wanted, "{profile}");
    }
}

/// A flag is written into a command line, so one that could end it, split
/// it or be read as something else than one flag is no flag.
#[test]
fn a_flag_that_is_not_one_flag_is_refused() {
    for flag in [
        "",
        "--",
        "-",
        "lang=en",
        "-lang=en",
        "/lang=en",
        "--Lang=en",
        "--=en",
        "--lang en",
        "--lang=en US",
        "--lang=\\\"en\\\"",
        "--a --user-data-dir=C:/x",
        "--lang=en\\n--b",
        "https://example.com/",
    ] {
        let said = refused(&format!("[browser]\nflags = [\"{flag}\"]"));
        assert!(said.starts_with("browser.flags holds `"), "{flag}: {said}");
        assert!(
            said.contains("the only flags a file may add"),
            "{flag}: {said}"
        );
    }
}

/// The agent can write the config file, so a flag is no way around a
/// safety rule: only the few that change how the window is shown pass.
/// Each of these opened the browser to another program, loaded code into
/// it, weakened it, or moved it to another profile.
#[test]
fn a_flag_that_does_more_than_change_how_the_window_is_shown_is_refused() {
    for flag in [
        "--remote-debugging-port=39333",
        "--remote-debugging-pipe",
        "--remote-allow-origins=*",
        "--load-extension=C:/x/ext",
        "--disable-extensions-except=C:/x/ext",
        "--no-sandbox",
        "--disable-web-security",
        "--allow-file-access-from-files",
        "--proxy-server=http://proxy.example:8080",
        "--ignore-certificate-errors",
        "--browser-subprocess-path=C:/x/other.exe",
        "--gpu-launcher=C:/x/other.exe",
        "--log-net-log=C:/Users/me/Documents/letter.docx",
        "--disk-cache-dir=C:/Users/me/Documents",
        "--profile-directory=Default",
        "--enable-features=msImplicitSignin",
        "--enable-automation",
        "--headless=new",
        "--app=https://example.com/",
        "--User-Data-Dir=C:/x",
        // A flag that is allowed, with a value that is not.
        "--lang=en;x",
        "--window-size=C:/x",
        "--lang=en\u{a0}--no-sandbox",
    ] {
        let said = refused(&format!("[browser]\nflags = [\"{flag}\"]"));
        assert!(
            said.contains("the only flags a file may add"),
            "{flag}: {said}"
        );
        // The message says which flags do pass.
        assert!(SHOWN.iter().all(|name| said.contains(name)), "{said}");
    }
    let shown = "[browser]\nflags = ['--lang=en-US', '--window-size=1280,800', \
                 '--window-position=0,0', '--force-device-scale-factor=1.5', \
                 '--start-maximized', '--force-dark-mode']";
    let browser = Config::from_toml(shown)
        .expect("each only shows the window")
        .browser;
    assert_eq!(browser.flags.len(), SHOWN.len());
}

/// The browser reads the folder's text itself, and Windows reads these
/// spellings as another folder than the text says: `User Data ` is
/// `User Data`, a browser's own, whatever the folder of that literal name
/// holds.
#[test]
fn a_folder_spelled_so_that_windows_reads_another_is_refused_as_text() {
    for profile in [
        r"C:\Users\me\AppData\Local\Microsoft\Edge\User Data ",
        r"C:\Users\me\AppData\Local\Microsoft\Edge\User Data.",
        r"C:\agent \profile",
        r"C:\agent.\profile",
        "C:/agent/profile ",
        r"C:\agent\.\profile",
        r"\\?\C:\agent\profile",
        r"\\.\C:\agent\profile",
        "//?/C:/agent/profile",
    ] {
        let said = refused(&format!("[browser]\nprofile = '{profile}'"));
        assert!(
            said.starts_with("browser.profile is `"),
            "{profile}: {said}"
        );
        assert!(
            said.contains("ends in a space or a dot") || said.contains("is read by Windows as"),
            "{profile}: {said}"
        );
    }
    // A browser sees no long path, and falls back to its own default
    // profile when it cannot make the folder it was told.
    let long = format!("C:/agent/{}", "a".repeat(PROFILE_CHARS));
    let said = refused(&format!("[browser]\nprofile = '{long}'"));
    assert!(
        said.contains("which is longer than 200 characters"),
        "{said}"
    );
    // The folders beside it have a number more, and the last must fit too.
    let of = |chars: usize| format!("[browser]\nprofile = 'C:/{}'", "a".repeat(chars - 3));
    Config::from_toml(&of(PROFILE_CHARS - 2)).expect("it fits with `-8`");
    let said = refused(&of(PROFILE_CHARS - 1));
    assert!(said.contains("browser.max_profiles allows"), "{said}");
    let alone = format!("{}\nmax_profiles = 1", of(PROFILE_CHARS));
    Config::from_toml(&alone).expect("it fits with no number");
}

#[test]
fn a_later_sessions_folder_is_beside_the_first_with_a_number_after_its_name() {
    let mut browser = Browser {
        // A slash at the end, or a dot in the name, changes neither.
        profile: PathBuf::from("D:/agent/my.profile/"),
        ..Browser::default()
    };
    assert_eq!(browser.folder(1), browser.profile);
    assert_eq!(browser.folder(2), Path::new("D:/agent/my.profile-2"));
    assert_eq!(browser.folder(12), Path::new("D:/agent/my.profile-12"));
    browser.profile = PathBuf::from("browser");
    assert_eq!(browser.folder(3), Path::new("browser-3"));
    let said = refused("[browser]\nmax_profiles = 0");
    assert_eq!(said, "browser.max_profiles must be at least 1");
}

/// The profile folder and the flags that keep the profile signed out are
/// offhand's to pass: a file that names one of them again could put the
/// browser on the person's own profile, or sign it in.
#[test]
fn a_flag_offhand_passes_itself_is_refused_whatever_its_value() {
    assert!(!SHOWN.contains(&PROFILE_FLAG));
    let own = SIGNED_OUT.iter().map(|flag| (*flag).to_owned());
    let renamed = [
        format!("{PROFILE_FLAG}=C:/Users/me/AppData/Local/Microsoft/Edge/User_Data"),
        PROFILE_FLAG.to_owned(),
        "--disable-features=Other".to_owned(),
        "--disable-features".to_owned(),
        "--disable-sync=0".to_owned(),
        "--disable-extensions=false".to_owned(),
        "--no-first-run".to_owned(),
    ];
    for flag in own.chain(renamed) {
        let said = refused(&format!("[browser]\nflags = ['{flag}']"));
        assert!(
            said.contains("the only flags a file may add"),
            "{flag}: {said}"
        );
    }
}

#[test]
fn a_relative_folder_is_taken_from_offhands_own_data_folder() {
    let data = scratch("data");
    let mut browser = Browser::default();
    browser.settle(Some(&data));
    assert_eq!(browser.profile, data.join("browser"));
    // A whole path stays where it points.
    let other = scratch("elsewhere");
    let elsewhere = other.join("profile");
    let mut whole = Browser {
        profile: elsewhere.clone(),
        ..Browser::default()
    };
    whole.settle(Some(&data));
    assert_eq!(whole.profile, elsewhere);
    // With no data folder a relative path is left for the platform to refuse.
    let mut nowhere = Browser::default();
    nowhere.settle(None);
    assert_eq!(nowhere.profile, PathBuf::from("browser"));
}

/// A browser's own profile folder as it is on disk: the file a Chromium
/// family browser keeps at its top, and a profile beside it.
fn browsers_own(name: &str) -> Scratch {
    let folder = scratch(name);
    fs::write(folder.join("Local State"), "{}").expect("a file is written");
    fs::create_dir(folder.join("Default")).expect("a folder is made");
    fs::write(folder.join("Default").join("Cookies"), "theirs").expect("a file is written");
    folder
}

fn refused_folder(folder: &Path) -> String {
    let error = own_folder(folder, false).expect_err("the folder is not offhand's to use");
    assert_eq!(error.code, ErrorCode::InvalidConfig);
    assert!(error.message.starts_with("browser.profile is `"));
    error.message
}

#[test]
fn a_folder_that_is_not_there_one_just_made_and_one_offhand_marked_are_its_own() {
    let folder = scratch("own");
    assert_eq!(own_folder(&folder.join("not").join("there"), false), Ok(()));
    // The caller made it just now, and it holds nothing.
    assert_eq!(own_folder(&folder, true), Ok(()));
    fs::write(folder.join(MARK), "").expect("a file is written");
    fs::write(folder.join("Local State"), "{}").expect("a file is written");
    assert_eq!(own_folder(&folder, false), Ok(()));
}

/// An empty folder that was there is somebody's: with `keep_profile` off
/// what they put there later would be removed.
#[test]
fn an_empty_folder_that_was_there_before_is_not_taken() {
    let downloads = scratch("downloads");
    let said = refused_folder(&downloads);
    assert!(said.contains("holds no mark of offhand's"), "{said}");
    // One the caller made that already holds something is not its own.
    fs::write(downloads.join("invoice.pdf"), "theirs").expect("a file is written");
    let error = own_folder(&downloads, true).expect_err("it holds a file");
    assert_eq!(error.code, ErrorCode::InvalidConfig);
}

/// Offhand empties a folder it marked, and all that is inside goes with it.
#[test]
fn a_folder_inside_one_offhand_marked_is_refused() {
    let folder = scratch("inside-marked");
    fs::write(folder.join(MARK), "").expect("a file is written");
    let said = refused_folder(&folder.join("work").join("deeper"));
    assert!(said.contains("inside a browser's own profile"), "{said}");
}

#[test]
fn a_browsers_own_profile_folder_is_refused_and_so_is_any_folder_inside_it() {
    let theirs = browsers_own("theirs");
    let said = refused_folder(&theirs);
    assert!(said.contains("holds no mark of offhand's"), "{said}");
    for inside in [
        theirs.join("Default"),
        theirs.join("Agent"),
        theirs.join("Agent").join("deeper"),
    ] {
        let said = refused_folder(&inside);
        let why = if inside.ends_with("Default") {
            "holds no mark of offhand's"
        } else {
            "is inside a browser's own profile folder"
        };
        assert!(said.contains(why), "{}: {said}", inside.display());
    }
    // A mark does not make a folder inside a browser's profile offhand's.
    let marked = theirs.join("Marked");
    fs::create_dir(&marked).expect("a folder is made");
    fs::write(marked.join(MARK), "").expect("a file is written");
    let said = refused_folder(&marked);
    assert!(
        said.contains("is inside a browser's own profile folder"),
        "{said}"
    );
    // `settle`, which a config load calls, reads no folder: a folder that
    // cannot be read fails the start of a browser and no other command.
    let mut browser = Browser {
        profile: theirs.to_path_buf(),
        ..Browser::default()
    };
    browser.settle(None);
    assert_eq!(browser.profile, theirs.to_path_buf());
    // Nothing of theirs was touched.
    let cookies = fs::read_to_string(theirs.join("Default").join("Cookies"));
    assert_eq!(cookies.expect("the file is there"), "theirs");
}

/// Any folder a person keeps files in is not offhand's: with
/// `keep_profile` off it would be emptied.
#[test]
fn a_folder_that_holds_anything_else_is_refused() {
    let documents = scratch("documents");
    fs::write(documents.join("letter.txt"), "dear").expect("a file is written");
    let said = refused_folder(&documents);
    assert!(said.contains("holds no mark of offhand's"), "{said}");
    // A file is no folder.
    let said = refused_folder(&documents.join("letter.txt"));
    assert!(said.contains("cannot be read"), "{said}");
}
