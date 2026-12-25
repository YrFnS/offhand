//! The token and its file.

use std::cell::Cell;
use std::fs;
use std::path::PathBuf;

use offhand_core::error::{Error, ErrorCode};

use super::token::{Token, name, of};

struct Folder(PathBuf);

impl Folder {
    fn new(test: &str) -> Self {
        let name = format!("offhand-token-{}-{test}", std::process::id());
        let folder = Self(std::env::temp_dir().join(name));
        _ = fs::remove_dir_all(&folder.0);
        folder
    }

    /// In a folder that is not there yet.
    fn file(&self) -> PathBuf {
        self.0.join("own").join("token")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

fn same(token: &Token, path: &PathBuf) -> bool {
    token.is(&fs::read_to_string(path).unwrap())
}

#[test]
fn it_is_made_once_and_kept() {
    let folder = Folder::new("kept");
    let made = Cell::new(0_u8);
    let random = |bytes: &mut [u8]| {
        made.set(made.get() + 1);
        bytes.fill(made.get());
        Ok(())
    };
    let first = of(&folder.file(), &random).unwrap();
    assert!(first.is(&"01".repeat(32)) && same(&first, &folder.file()));
    let again = of(&folder.file(), &random).unwrap();
    assert!(again.is(&"01".repeat(32)));
    fs::remove_file(folder.file()).unwrap();
    assert!(of(&folder.file(), &random).unwrap().is(&"02".repeat(32)));
}

#[cfg(unix)]
#[test]
fn it_is_the_persons_alone() {
    use std::os::unix::fs::PermissionsExt as _;
    let folder = Folder::new("alone");
    let random = |bytes: &mut [u8]| {
        bytes.fill(7);
        Ok(())
    };
    of(&folder.file(), &random).unwrap();
    let mode = |path: &std::path::Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&folder.file()), 0o600);
    assert_eq!(mode(folder.file().parent().unwrap()), 0o700);
    for open in [0o640, 0o604, 0o620] {
        fs::set_permissions(folder.file(), fs::Permissions::from_mode(open)).unwrap();
        let error = of(&folder.file(), &random).err().unwrap();
        assert!(error.message.contains("others than you"), "{error}");
    }
}

#[test]
fn a_file_with_something_else_is_no_token_and_is_not_repeated() {
    let folder = Folder::new("other");
    fs::create_dir_all(folder.file().parent().unwrap()).unwrap();
    let random = |_: &mut [u8]| panic!("a file that is there is not made again");
    for text in ["", "hunter2", &"g".repeat(64), &"ab".repeat(64)] {
        fs::write(folder.file(), text).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            fs::set_permissions(folder.file(), fs::Permissions::from_mode(0o600)).unwrap();
        }
        let error = of(&folder.file(), &random).err().unwrap();
        assert_eq!(error.code, ErrorCode::Io);
        assert!(error.message.contains("mcp.token_file"), "{error}");
        assert!(text.is_empty() || !error.message.contains(text), "{error}");
    }
}

#[test]
fn a_system_with_no_random_bytes_gives_no_token() {
    let folder = Folder::new("none");
    let none = |_: &mut [u8]| Err(Error::new(ErrorCode::Io, "none"));
    assert!(of(&folder.file(), &none).is_err());
    assert!(!folder.file().exists());
}

#[test]
fn the_systems_random_bytes_are_not_the_same_twice() {
    let random = &crate::this_os::random as super::token::Random<'_>;
    let names = [name(random).unwrap(), name(random).unwrap()];
    assert!(names[0] != names[1] && names[0].len() == 64, "{names:?}");
}
