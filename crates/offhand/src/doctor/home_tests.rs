//! A report that is shared does not hold the account name, however the
//! environment or the caller spells the home folder.

use super::home::tilde;

#[test]
fn the_home_folder_is_shown_as_a_tilde() {
    let home = "/home/sam";
    for windows in [false, true] {
        let tilde = |text: &str, home: &str| tilde(text, home, windows);
        assert_eq!(tilde("/home/sam/c.toml: bad", home), "~/c.toml: bad");
        assert_eq!(tilde("/etc/c.toml", home), "/etc/c.toml");
        // Another account whose name only begins the same way keeps its name.
        for other in ["/home/samuel/c.toml", "/home/sam-2", "/home/sam.old/c"] {
            assert_eq!(tilde(other, home), other);
        }
        assert_eq!(tilde("/home/samuel /home/sam/c", home), "/home/samuel ~/c");
        // The folder itself, in the middle of what is said of it.
        assert_eq!(tilde("/home/sam: denied", home), "~: denied");
        assert_eq!(
            tilde("in `/home/sam`. In /home/sam.", home),
            "in `~`. In ~."
        );
        for nothing in ["/", "//", "", "."] {
            assert_eq!(tilde("/etc/c.toml", nothing), "/etc/c.toml");
        }
    }
}

#[test]
fn slashes_that_change_nothing_hide_nothing() {
    for home in ["/home/x", "/home/x/", "/home//x", "//home/./x//"] {
        for path in ["/home/x/no.toml", "/home//x/no.toml", "//home/x/no.toml"] {
            assert_eq!(tilde(path, home, false), "~/no.toml", "{home}: {path}");
        }
        assert_eq!(tilde("/home/./x//no.toml", home, false), "~//no.toml");
    }
    // Where a backslash and a capital are parts of a name, they are another.
    for other in ["/home/X/no.toml", "\\home\\x\\no.toml"] {
        assert_eq!(tilde(other, "/home/x", false), other);
    }
}

#[test]
fn on_windows_neither_case_nor_the_kind_of_slash_counts() {
    for home in [r"C:\Users\Zoë", r"c:/users/zoë/"] {
        for path in [
            r"C:\Users\Zoë\no.toml",
            r"c:\users\ZOË\no.toml",
            r"C:\\Users\\Zoë\no.toml",
            r"C:/Users/zoë\no.toml",
        ] {
            assert_eq!(tilde(path, home, true), r"~\no.toml", "{home}: {path}");
        }
        let other = r"C:\Users\Zoëlle\no.toml";
        assert_eq!(tilde(other, home, true), other);
        assert_eq!(tilde(r"\\?\C:\Users\Zoë\c", home, true), r"\\?\~\c");
    }
}
