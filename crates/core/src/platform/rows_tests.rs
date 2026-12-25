//! Tests for `rows`.

use super::LoadedRows;

/// A list of `all` rows of one height, of which `loaded` have an element and
/// `room` fit on screen. One more is cut at each edge.
fn list(all: usize, loaded: usize, room: f64) -> LoadedRows {
    LoadedRows {
        loaded,
        on_screen: (room.ceil() as usize + 1).min(loaded),
        side_by_side: 1,
        all: None,
        view_percent: (room / all as f64 * 100.0).min(100.0),
    }
}

#[test]
fn a_list_that_shows_too_little_of_its_height_for_its_rows_misses_some() {
    // A list of WPF loads the rows on screen, or a page more on each side.
    for (all, loaded, room) in [
        (500, 16, 15.0),
        (500, 45, 14.6),
        (100_000, 45, 15.0),
        (60, 30, 10.0),
        (400, 5, 3.0),
        (400, 4, 1.0),
        (400, 2, 0.8),
    ] {
        let list = list(all, loaded, room);
        assert!(list.some_missing(), "{list:?}");
    }
}

#[test]
fn a_list_that_is_loaded_whole_misses_none() {
    for all in [1, 2, 3, 5, 12, 17, 60, 500, 20_000] {
        for room in [0.7, 1.0, 1.5, 2.0, 3.2, 10.0, 15.9, 40.0] {
            let list = list(all, all, room);
            assert!(!list.some_missing(), "{list:?}");
        }
    }
    // Nor does one whose rows were not told from what else is in it.
    assert!(!list(500, 0, 10.0).some_missing());
}

#[test]
fn a_grid_of_icons_has_a_whole_line_cut_at_each_edge() {
    // 100 icons, 10 side by side, and room for 3 lines of the 10.
    let grid = |loaded| LoadedRows {
        loaded,
        on_screen: 50,
        side_by_side: 10,
        // It counts the lines.
        all: Some(10),
        view_percent: 30.0,
    };
    assert!(!grid(100).some_missing());
    assert!(grid(60).some_missing());
}

#[test]
fn the_apps_own_count_says_it_for_certain() {
    let table = |loaded, all| LoadedRows {
        all: Some(all),
        ..list(40, loaded, 38.0)
    };
    assert!(table(39, 40).some_missing(), "a single row");
    assert!(!table(40, 40).some_missing());
}

#[test]
fn a_height_the_app_does_not_say_says_nothing() {
    for view_percent in [0.0, -1.0, 100.0, f64::NAN] {
        let list = LoadedRows {
            view_percent,
            ..list(500, 16, 15.0)
        };
        assert!(!list.some_missing(), "{view_percent}");
    }
}
