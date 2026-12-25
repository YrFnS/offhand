//! Which profile folder each of several sessions gets, when they ask one
//! after the other, at the same moment, and after one whose browser is still
//! ending. Nothing here starts a browser: a file held open stands in for it.

use std::fs::{self, File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::Barrier;
use std::thread;
use std::time::{Duration, Instant};

use offhand_core::config::{Browser, MARK, PROFILE_CHARS};
use offhand_core::error::{Error, ErrorCode};

use super::profile::{Profile, real};
use super::profile_tests::{browsers_own, junction, names, scratch};

/// Settings with `profile` in `root`, and at most `most` folders.
fn settings(root: &Path, most: u32, keep: bool) -> Browser {
    Browser {
        profile: root.join("profile"),
        max_profiles: most,
        keep_profile: keep,
        ..Browser::default()
    }
}

/// What a session gets while no browser is ending.
fn take(settings: &Browser) -> Result<Profile, Error> {
    Profile::first_free(settings, || false)
}

fn refused(settings: &Browser) -> Error {
    take(settings).err().expect("it is refused")
}

/// The name of the folder that was taken.
fn name(taken: &Profile) -> String {
    let name = taken.folder.file_name().expect("it has a name");
    name.to_string_lossy().into_owned()
}

/// Opens the file at `path`, made when it is not there, shared with nobody.
fn held(path: &Path) -> File {
    let mut file = OpenOptions::new();
    file.write(true).create(true).truncate(false).share_mode(0);
    file.open(path).expect("the file is opened")
}

#[test]
fn a_session_takes_the_first_folder_that_no_other_has_until_there_is_none() {
    let root = scratch("numbers");
    let three = settings(&root, 3, true);
    let mut held: Vec<_> = (0..3).map(|_| take(&three).expect("one is free")).collect();
    let taken: Vec<String> = held.iter().map(name).collect();
    assert_eq!(taken, ["profile", "profile-2", "profile-3"]);
    let none = refused(&three);
    assert_eq!(none.code, ErrorCode::Refused);
    for part in ["may have 3 (browser.max_profiles)", "profile-3`", "Wait"] {
        assert!(none.message.contains(part), "{part}: {none}");
    }
    // The number that is free again is the next one's, and none is added.
    drop(held.remove(1));
    assert_eq!(name(&take(&three).expect("one is free")), "profile-2");
    assert_eq!(names(&root), taken);
}

/// Only a spare in the place of a folder that is kept: with nothing kept,
/// every session starts signed in nowhere.
#[test]
fn a_session_on_a_spare_is_told_so_when_there_is_a_kept_folder() {
    for keep in [true, false] {
        let root = scratch(if keep { "told" } else { "not-told" });
        let settings = settings(&root, 2, keep);
        let (first, next) = (take(&settings).unwrap(), take(&settings).unwrap());
        assert_eq!([name(&first), name(&next)], ["profile", "profile-2"]);
        assert_eq!(first.stands_in(&settings), None);
        let said = next.stands_in(&settings);
        assert_eq!(said.is_some(), keep, "{said:?}");
        assert!(said.is_none_or(|said| said.contains("signed in nowhere")));
    }
}

/// The first round makes the folders, where a session can find one that
/// another has made and not marked yet. The second finds them there.
#[test]
fn sessions_that_start_at_the_same_moment_each_get_a_folder_of_their_own() {
    const SESSIONS: usize = 8;
    for again in 0..5 {
        let root = scratch(&format!("race-{again}"));
        let settings = settings(&root, SESSIONS as u32, false);
        for round in ["made", "there"] {
            let gate = Barrier::new(SESSIONS);
            let taken: Vec<Profile> = thread::scope(|scope| {
                let session = || {
                    gate.wait();
                    take(&settings)
                };
                let all: Vec<_> = (0..SESSIONS).map(|_| scope.spawn(session)).collect();
                let all = all.into_iter().map(|one| one.join().expect("it ran"));
                all.map(|one| one.expect(round)).collect()
            });
            let mut of: Vec<String> = taken.iter().map(name).collect();
            of.sort();
            assert_eq!(of, names(&root), "{round}: no two have one folder");
            assert_eq!(of.len(), SESSIONS);
        }
    }
}

/// Somebody else's folder of such a name is passed over and left as it is.
/// The one the settings name is an error, and nothing is made beside it.
#[test]
fn a_numbered_folder_that_is_not_offhands_is_passed_over_and_not_touched() {
    let root = scratch("numbered-theirs");
    let four = settings(&root, 4, false);
    let theirs = browsers_own(&root);
    fs::rename(&theirs, root.join("profile-2")).expect("it has the name now");
    fs::create_dir(root.join("profile-3")).expect("an empty folder is made");
    let first = take(&four).expect("the first is free");
    let next = take(&four).expect("the fourth is free");
    assert_eq!([name(&first), name(&next)], ["profile", "profile-4"]);
    assert_eq!(refused(&four).code, ErrorCode::Refused);
    drop((first, next));
    assert_eq!(names(&root.join("profile-2")), ["Default", "Local State"]);
    assert!(names(&root.join("profile-3")).is_empty());

    let other = scratch("first-theirs");
    fs::create_dir(other.join("profile")).expect("an empty folder is made");
    let not_own = refused(&settings(&other, 4, false));
    assert_eq!(not_own.code, ErrorCode::InvalidConfig);
    assert_eq!(names(&other), ["profile"]);
}

/// Leaves a cookie in the folder of `taken`, as a browser does.
fn signs_in(taken: &Profile) {
    fs::write(taken.folder.join("Cookies"), name(taken)).expect("a file is written");
}

/// The sign-ins of the first folder are for whoever has it next. Those of
/// a spare are nobody's once its session has ended.
#[test]
fn only_the_first_folder_is_kept_and_a_spare_is_empty_for_every_session() {
    let root = scratch("kept-one");
    let two = settings(&root, 2, true);
    for _ in 0..2 {
        let (first, spare) = (take(&two).expect("free"), take(&two).expect("free"));
        assert_eq!([name(&first), name(&spare)], ["profile", "profile-2"]);
        assert_eq!(names(&spare.folder), [MARK]);
        signs_in(&first);
        signs_in(&spare);
        drop((first, spare));
        assert_eq!(names(&root.join("profile")), ["Cookies", MARK]);
        assert_eq!(names(&root.join("profile-2")), [MARK]);
    }
}

/// Another config file may name `profile-2` as its own, with sign-ins that
/// are to stay: that is no spare, whoever is at work. Nor is a link, though
/// it leads to a folder offhand made.
#[test]
fn a_profile_another_config_names_is_no_spare_and_is_left_as_it_is() {
    let root = scratch("two-configs");
    let four = settings(&root, 4, true);
    let named = Profile::take(&root.join("profile-2"), true).expect("made and taken");
    signs_in(&named);
    drop(named);
    let kept = Profile::take(&root.join("elsewhere"), true).expect("made and taken");
    signs_in(&kept);
    drop(kept);
    junction(&root.join("profile-3"), &root.join("elsewhere"));

    let first = take(&four).expect("the first is free");
    Profile::clear_spares(&four);
    let spare = take(&four).expect("the fourth is free");
    assert_eq!([name(&first), name(&spare)], ["profile", "profile-4"]);
    drop((first, spare));
    Profile::clear_spares(&four);
    for kept in ["profile-2", "elsewhere"] {
        assert_eq!(names(&root.join(kept)), ["Cookies", MARK], "{kept}");
    }
    // A spare that a config names later is kept from then on, and what one
    // session had left in it is not handed on.
    fs::write(root.join("profile-4").join("Cookies"), "left").expect("a file is written");
    let named = Profile::take(&root.join("profile-4"), true).expect("taken");
    assert_eq!(names(&named.folder), [MARK]);
    signs_in(&named);
    drop(named);
    Profile::clear_spares(&settings(&root, 9, true));
    assert_eq!(names(&root.join("profile-4")), ["Cookies", MARK]);
}

/// What is inside a spare goes with it, so no config may keep a profile
/// there.
#[test]
fn a_profile_inside_a_spare_is_not_taken() {
    let root = scratch("inside-spare");
    let two = settings(&root, 2, true);
    drop((take(&two).expect("free"), take(&two).expect("free")));
    let work = root.join("profile-2").join("work");
    let inside = Profile::take(&work, true).err().expect("it would be lost");
    assert_eq!(inside.code, ErrorCode::InvalidConfig);
    assert_eq!(names(&root.join("profile-2")), [MARK]);
}

/// Sign-ins of the session before are in a spare that cannot be emptied, so
/// it is given to nobody, and the answer says what is wrong with it.
#[test]
fn a_spare_that_cannot_be_emptied_is_passed_over_and_the_answer_says_so() {
    let root = scratch("full-spare");
    let two = settings(&root, 2, true);
    let first = take(&two).expect("the first is free");
    drop(take(&two).expect("the second is free"));
    let stays = held(&root.join("profile-2").join("lockfile"));
    let none = refused(&two);
    assert_eq!(none.code, ErrorCode::Refused);
    let why = "profile-2` could not be emptied";
    assert!(none.message.contains(why), "{none}");
    let next = take(&settings(&root, 3, true)).expect("the third is free");
    assert_eq!(name(&next), "profile-3");
    drop((first, next, stays));
}

/// A mark that no session can open is no reason to give up on the others.
#[test]
fn a_spare_whose_mark_cannot_be_opened_is_passed_over_and_the_answer_says_so() {
    let root = scratch("read-only-mark");
    let two = settings(&root, 2, true);
    let first = take(&two).expect("the first is free");
    drop(take(&two).expect("the second is free"));
    let mark = root.join("profile-2").join(MARK);
    let read_only = |set| {
        let mut rights = fs::metadata(&mark).expect("it is there").permissions();
        rights.set_readonly(set);
        fs::set_permissions(&mark, rights).expect("the file is changed");
    };
    read_only(true);
    let next = take(&settings(&root, 3, true)).map(|taken| name(&taken));
    let none = refused(&two);
    read_only(false);
    drop(first);
    assert_eq!(next.expect("the third is free"), "profile-3");
    assert_eq!(none.code, ErrorCode::Refused);
    let why = "could not mark the browser's profile folder";
    assert!(none.message.contains(why), "{none}");
}

/// A spare is looked for by its name, whatever numbers are gone or are past
/// `browser.max_profiles` now, and each session that gets a folder looks.
#[test]
fn a_session_empties_the_spares_that_killed_ones_left_whatever_their_numbers() {
    let root = scratch("gap");
    let five = settings(&root, 5, true);
    let held: Vec<_> = (0..5).map(|_| take(&five).expect("one is free")).collect();
    drop(held);
    fs::remove_dir_all(root.join("profile-2")).expect("the folder is removed");
    let left = ["profile-3", "profile-5"].map(|name| root.join(name));
    for left in &left {
        fs::write(left.join("Cookies"), "left").expect("a file is written");
    }
    let first = Profile::for_session(&settings(&root, 3, true), || false);
    let first = first.expect("the first is free");
    let began = Instant::now();
    while left.iter().any(|left| names(left) != [MARK]) {
        assert!(began.elapsed() < Duration::from_secs(10), "they stay full");
        thread::sleep(Duration::from_millis(20));
    }
    drop(first);
}

/// A killed session empties nothing. The next to start a browser has the
/// first folder and empties the spares, but for one that is in use.
#[test]
fn what_killed_sessions_left_in_spares_is_removed_by_the_next_session() {
    let root = scratch("left-full");
    let four = settings(&root, 4, true);
    let mut held: Vec<_> = (0..4).map(|_| take(&four).expect("one is free")).collect();
    drop(held.drain(..2));
    let in_use = held.remove(0);
    signs_in(&in_use);
    drop(held);
    for left in ["profile-2", "profile-4"] {
        fs::create_dir_all(root.join(left).join("Default")).expect("a folder is made");
        fs::write(root.join(left).join("Cookies"), "left").expect("a file is written");
    }
    let _first = take(&four).expect("the first is free");
    Profile::clear_spares(&four);
    assert_eq!(names(&root.join("profile-2")), [MARK]);
    assert_eq!(names(&in_use.folder), ["Cookies", MARK]);
    assert_eq!(names(&root.join("profile-4")), [MARK]);
    // It makes none.
    Profile::clear_spares(&settings(&root, 9, true));
    assert_eq!(names(&root).len(), 4);
}

/// The browser of a session that was killed has files open for a moment
/// after the folder is free: the next session waits for them, and empties a
/// folder that is not kept. When they stay open it takes the next folder.
#[test]
fn a_folder_whose_files_are_still_open_is_waited_for_and_then_passed_over() {
    for keep in [false, true] {
        let root = scratch(if keep { "ending-kept" } else { "ending" });
        let two = settings(&root, 2, keep);
        drop(take(&two).expect("it is made"));
        let folder = root.join("profile");
        // As a browser that still runs, and then as one that has only files
        // below the top open, which is looked for while one is ending.
        fs::create_dir(folder.join("Default")).expect("a folder is made");
        for (file, ending) in [("lockfile", false), ("Default/Cookies", true)] {
            fs::create_dir_all(folder.join("Default")).expect("a folder is made");
            let open = held(&folder.join(file));
            let ends = thread::spawn(move || {
                thread::sleep(Duration::from_millis(300));
                drop(open);
            });
            let began = Instant::now();
            let taken = Profile::first_free(&two, || ending).expect("it is free soon");
            assert!(began.elapsed() > Duration::from_millis(200), "{file}");
            ends.join().expect("the file was closed");
            assert_eq!(name(&taken), "profile", "{file}");
            assert_eq!(folder.join(file).exists(), keep, "{file}");
        }
        let stays = held(&folder.join("lockfile"));
        let taken = take(&two).expect("the second is free");
        assert_eq!(name(&taken), "profile-2");
        drop(stays);
        assert!(folder.join(MARK).exists());
    }
}

/// The path with the last number is what must fit, for the first session.
#[test]
fn a_folder_with_no_room_for_its_number_is_refused_before_anything_is_made() {
    let root = scratch("no-room");
    // As Windows has it: the temporary folder may be spelled shorter
    // (`RUNNER~1`), and both spellings must fit.
    let root = real(&root).expect("the folder is there");
    let used = root.display().to_string().encode_utf16().count() + 1;
    let of = |chars: usize| Browser {
        profile: root.join("a".repeat(chars - used)),
        ..Browser::default()
    };
    let no_room = refused(&of(PROFILE_CHARS - 1));
    assert_eq!(no_room.code, ErrorCode::InvalidConfig);
    assert!(names(&root).is_empty());
    assert!(take(&of(PROFILE_CHARS - 2)).is_ok());
}
