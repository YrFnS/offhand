//! The session and executor: parsed commands become platform calls.
//!
//! A line takes one path: `admit` checks it against the screen as `fresh`
//! reads it at that moment (the safety gate included, and through `ask` the
//! person at the machine when the gate wants them) and returns a `Step`,
//! and only a `Step` reaches the code that calls the platform. Before each
//! line, `stop_key` looks whether the person at the machine has stopped the
//! session. A line that calls its element by name is given the element's
//! number by `names` first, and `opening` runs it in the window that the
//! last `open` line before it brought, which `brought` finds. `line` is
//! that path, and in auto mode `auto` chooses its mode for each line.
//! Before drive mode posts input, `front` reads the session's
//! window: it must be in front, and hold each point the pointer goes to.
//! A point a line names is a pixel of the picture last sent of that
//! window, which `point` maps into the window as it is, in every mode.
//! A `window` line acts on that window as a whole (see `window`).
//! While a menu is open, `menu` refuses the keys and the clicks it would
//! take in the place of the element a line names.
//! Drive mode looks at the stop key again before each event it posts, and
//! `pause` looks there for the person's own mouse and keyboard, which
//! pause the session. With `drive.pointer_speed` set, `travel` lays a
//! pointer move out as the steps of an eased way, each an event of its own.
//! A drag of drive mode rests short of its end and before its release,
//! judges its end once more there, and lets go where it began when it is
//! cut short (`drag`).
//! After a batch that acted, `change` looks at the window again and tells
//! the caller whether it changed, and `settle` reads it anew once it has
//! come to rest, for a caller that shows its model the window next.
//!
//! A session of an agent in the shared list claims its window before the
//! first line that acts on it, and tells the list what it does (`shared`).
//! It may have more than one window, and works on one at a time (`several`).

mod admit;
mod ahead;
#[cfg(test)]
mod ahead_tests;
mod arrived;
mod ask;
mod auto;
mod background;
mod batch;
mod brought;
mod change;
mod choose;
mod clipboard;
mod clock;
mod close;
mod covered;
mod cut;
mod double;
mod drag;
mod drive;
mod fill;
mod fresh;
mod front;
mod glance;
mod guide;
#[cfg(test)]
mod guide_tests;
mod held;
mod hold;
mod last_seen;
mod lasting;
#[cfg(test)]
mod lasting_tests;
mod limits;
mod line;
mod little;
mod look;
mod marks;
#[cfg(test)]
mod marks_tests;
mod menu;
mod names;
mod opened_in;
mod opening;
mod own_desktop;
mod own_drag;
mod own_input;
mod own_mouse;
mod own_post;
mod pause;
mod paused;
mod piece;
mod point;
mod rejudge;
mod result;
mod settle;
mod several;
mod shapes;
#[cfg(test)]
mod shapes_tests;
mod shared;
mod side;
mod state;
mod step;
mod stop_key;
mod took;
#[cfg(test)]
mod took_tests;
mod travel;
mod upload;
#[cfg(test)]
mod upload_tests;
mod window;

pub use ahead::{Over, ask_ahead, hold_ahead};
pub use arrived::Arrived;
pub use auto::RealInput;
pub use batch::Session;
pub use brought::ChooseWindow;
pub use change::Screen;
pub use hold::plan as held_lines;
pub use opening::{by_name, looks, needs_no_window};
pub use point::names_one as names_a_point;
pub use result::{BatchResult, Clips, Stop, Way};
pub use settle::Settled;
pub use several::Before;
pub use side::Side;
pub use stop_key::{HALTED, OVERTAKEN};

#[cfg(test)]
mod admit_tests;
#[cfg(test)]
mod ask_hidden_tests;
#[cfg(test)]
mod ask_tests;
#[cfg(test)]
mod askable_tests;
#[cfg(test)]
mod auto_fill_tests;
#[cfg(test)]
mod auto_pause_tests;
#[cfg(test)]
mod auto_person_tests;
#[cfg(test)]
mod auto_tests;
#[cfg(test)]
mod background_tests;
#[cfg(test)]
mod batch_tests;
#[cfg(test)]
mod brought_tests;
#[cfg(test)]
mod change_tests;
#[cfg(test)]
mod choose_tests;
#[cfg(test)]
mod clipboard_tests;
#[cfg(test)]
mod clock_tests;
#[cfg(test)]
mod close_tests;
#[cfg(test)]
mod confirm_tests;
#[cfg(test)]
mod covered_real_tests;
#[cfg(test)]
mod covered_tests;
#[cfg(test)]
mod cut_tests;
#[cfg(test)]
mod dialog_tests;
#[cfg(test)]
mod drag_tests;
#[cfg(test)]
mod drawn_menu_tests;
#[cfg(test)]
mod drive_tests;
#[cfg(test)]
mod fill_tests;
#[cfg(test)]
mod fixtures;
#[cfg(test)]
mod focus_tests;
#[cfg(test)]
mod fresh_tests;
#[cfg(test)]
mod front_cover_tests;
#[cfg(test)]
mod front_tests;
#[cfg(test)]
mod glance_tests;
#[cfg(test)]
mod held_tests;
#[cfg(test)]
mod hold_tests;
#[cfg(test)]
mod last_seen_tests;
#[cfg(test)]
mod limits_tests;
#[cfg(test)]
mod look_tests;
#[cfg(test)]
mod menu_tests;
#[cfg(test)]
mod midway_tests;
#[cfg(test)]
mod names_container_tests;
#[cfg(test)]
mod names_held_tests;
#[cfg(test)]
mod names_tests;
#[cfg(test)]
mod names_twin_tests;
#[cfg(test)]
mod open_tests;
#[cfg(test)]
mod opened_in_tests;
#[cfg(test)]
mod opening_tests;
#[cfg(test)]
mod own_address_tests;
#[cfg(test)]
mod own_break_tests;
#[cfg(test)]
mod own_combination_tests;
#[cfg(test)]
mod own_desktop_tests;
#[cfg(test)]
mod own_drag_tests;
#[cfg(test)]
mod own_input_point_tests;
#[cfg(test)]
mod own_input_shown_tests;
#[cfg(test)]
mod own_input_stop_tests;
#[cfg(test)]
mod own_input_tests;
#[cfg(test)]
mod own_input_text_tests;
#[cfg(test)]
mod own_key_tests;
#[cfg(test)]
mod own_mouse_tests;
#[cfg(test)]
mod own_named_tests;
#[cfg(test)]
mod own_page_tests;
#[cfg(test)]
mod own_press_tests;
#[cfg(test)]
mod owned_tests;
#[cfg(test)]
mod pause_grace_tests;
#[cfg(test)]
mod pause_tests;
#[cfg(test)]
mod paused_tests;
#[cfg(test)]
mod piece_tests;
#[cfg(test)]
mod point_fixtures;
#[cfg(test)]
mod point_over_tests;
#[cfg(test)]
mod point_press_tests;
#[cfg(test)]
mod point_rim_tests;
#[cfg(test)]
mod point_tests;
#[cfg(test)]
mod press_again_tests;
#[cfg(test)]
mod rejudge_tests;
#[cfg(test)]
mod repeat_tests;
#[cfg(test)]
mod settle_glanced_tests;
#[cfg(test)]
mod settle_long_tests;
#[cfg(test)]
mod settle_named_tests;
#[cfg(test)]
mod settle_tests;
#[cfg(test)]
mod several_room_tests;
#[cfg(test)]
mod several_tests;
#[cfg(test)]
mod shared_tests;
#[cfg(test)]
mod side_tests;
#[cfg(test)]
mod state_check_tests;
#[cfg(test)]
mod state_tests;
#[cfg(test)]
mod stop_key_tests;
#[cfg(test)]
mod stop_turns_tests;
#[cfg(test)]
mod travel_cover_tests;
#[cfg(test)]
mod travel_tests;
#[cfg(test)]
mod unread_tests;
#[cfg(test)]
mod window_front_tests;
#[cfg(test)]
mod window_maximize_tests;
#[cfg(test)]
mod window_picture_tests;
#[cfg(test)]
mod window_restore_tests;
#[cfg(test)]
mod window_rules_tests;
#[cfg(test)]
mod window_tests;
