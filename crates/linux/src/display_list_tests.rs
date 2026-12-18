use crate::display_list::scale_percent;

#[test]
fn ninety_six_dots_to_the_inch_is_100_percent() {
    assert_eq!(scale_percent("Xft.dpi:\t96\n"), 100);
    assert_eq!(scale_percent("Xft.dpi: 144"), 150);
    assert_eq!(scale_percent("Xft.dpi:192"), 200);
    assert_eq!(scale_percent("Xft.dpi: 120.5"), 126);
}

#[test]
fn the_line_is_found_among_the_others() {
    let resources = "Xcursor.size:\t24\nXft.antialias:\t1\nXft.dpi:\t144\nXft.rgba:\trgb\n";
    assert_eq!(scale_percent(resources), 150);
}

#[test]
fn no_setting_is_100_percent() {
    assert_eq!(scale_percent(""), 100);
    assert_eq!(scale_percent("Xcursor.size:\t24\n"), 100);
    // Another program's setting of the same name is not the desktop's.
    assert_eq!(scale_percent("xterm.Xft.dpi: 144\n"), 100);
}

#[test]
fn a_setting_that_is_no_size_is_100_percent() {
    for bad in [
        "Xft.dpi: big",
        "Xft.dpi:",
        "Xft.dpi: 0",
        "Xft.dpi: -96",
        "Xft.dpi: NaN",
    ] {
        assert_eq!(scale_percent(bad), 100, "{bad}");
    }
}

#[test]
fn a_size_outside_half_to_five_times_is_not_believed() {
    for outside in [
        "Xft.dpi: 0.4",
        "Xft.dpi: 47.9",
        "Xft.dpi: 480.1",
        "Xft.dpi: 4294967295",
        "Xft.dpi: 1e300",
        "Xft.dpi: inf",
    ] {
        assert_eq!(scale_percent(outside), 100, "{outside}");
    }
    // Both ends are believed.
    assert_eq!(scale_percent("Xft.dpi: 48"), 50);
    assert_eq!(scale_percent("Xft.dpi: 480"), 500);
}
