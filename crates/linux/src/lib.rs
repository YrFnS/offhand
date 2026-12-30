//! The Linux platform, on an X11 desktop. So far it lists the windows the
//! window manager manages, the running apps that own one and the displays,
//! reads the elements of a window, one of its elements again and the one
//! that has its keyboard, acts on an element through accessibility calls
//! (`act`), takes a picture of a window or a display, posts mouse and key
//! input through XTEST, types text whatever the keyboard layout
//! (`typing`), watches one key of the keyboard for the stop key and
//! watches the person's own mouse and keyboard, so that drive mode runs
//! and their input pauses it, and asks the window manager to move,
//! resize, minimize, maximize or restore a window or bring it to the front
//! (`window_control`). The question to the person at the machine is a
//! small window with a No and a Yes, which only their own mouse answers
//! (`dialog`). On XWayland the two watches answer `unsupported`, and so
//! nothing posts input there (`xwayland`).
//!
//! It speaks the X11 protocol itself, over the Unix socket of the display
//! `DISPLAY` names, which is one of this computer or is refused, and a
//! listing or a picture asks the server only: no request of one waits on
//! an app. A window's elements come from its app, over the accessibility
//! bus (AT-SPI on D-Bus), which is a Unix socket of this computer too or
//! is refused; there every wait for the app has the same limit as a wait
//! for the server. The one window offhand makes on Linux is that question,
//! and `window_list` leaves it out, so no caller lists it, reads it or acts
//! on it. Off Linux the crate is empty.
//!
//! `open` needs no X server: it starts an app by its name, and a folder or
//! an address with the app the desktop has for it, from the desktop's own
//! `.desktop` and `mimeapps.list` files and with no shell (`open`).

#![cfg(target_os = "linux")]

mod a11y_bus;
#[cfg(test)]
mod a11y_bus_tests;
mod act;
#[cfg(test)]
mod act_plan_tests;
#[cfg(test)]
mod act_refuse_tests;
#[cfg(test)]
mod act_select_tests;
#[cfg(test)]
mod act_tests;
mod acting;
#[cfg(test)]
mod acting_tests;
mod action_names;
mod app_list;
#[cfg(test)]
mod app_list_tests;
mod ask_hidden;
#[cfg(test)]
mod ask_hidden_tests;
mod atspi;
mod bus;
mod bus_address;
#[cfg(test)]
mod bus_address_tests;
#[cfg(test)]
mod bus_answer_tests;
#[cfg(test)]
mod bus_tests;
mod capture;
#[cfg(test)]
mod capture_composite_tests;
#[cfg(test)]
mod capture_depth_tests;
#[cfg(test)]
mod capture_edge_tests;
#[cfg(test)]
mod capture_menu_tests;
#[cfg(test)]
mod capture_own_tests;
#[cfg(test)]
mod capture_race_tests;
#[cfg(test)]
mod capture_tests;
mod clipboard;
#[cfg(test)]
mod clipboard_tests;
mod closes;
#[cfg(test)]
mod closes_tests;
mod combo;
#[cfg(test)]
mod combo_tests;
mod desktop_entry;
#[cfg(test)]
mod desktop_entry_tests;
mod dialog;
mod dialog_arabic;
#[cfg(test)]
mod dialog_arabic_tests;
mod dialog_font;
mod dialog_judge;
#[cfg(test)]
mod dialog_live_device;
#[cfg(test)]
mod dialog_live_support;
#[cfg(test)]
mod dialog_live_tests;
mod dialog_order;
#[cfg(test)]
mod dialog_order_tests;
mod dialog_paint;
#[cfg(test)]
mod dialog_person_tests;
mod dialog_text;
#[cfg(test)]
mod dialog_text_tests;
mod display_list;
#[cfg(test)]
mod display_list_tests;
mod display_name;
#[cfg(test)]
mod display_name_tests;
mod drawn;
#[cfg(test)]
mod drawn_agent_tests;
#[cfg(test)]
mod drawn_asked_tests;
mod drawn_rules;
#[cfg(test)]
mod drawn_rules_tests;
#[cfg(test)]
mod drawn_tests;
mod ending;
#[cfg(test)]
mod ending_tests;
mod exec;
#[cfg(test)]
mod exec_tests;
mod frame;
#[cfg(test)]
mod frame_place_tests;
#[cfg(test)]
mod frame_tests;
mod frames;
#[cfg(test)]
mod frames_tests;
mod gone;
mod handles;
#[cfg(test)]
mod handles_tests;
mod input;
#[cfg(test)]
mod input_tests;
mod installed;
#[cfg(test)]
mod installed_tests;
mod key_store;
#[cfg(test)]
mod key_store_tests;
mod keyboard;
#[cfg(test)]
mod keyboard_tests;
mod keysym;
#[cfg(test)]
mod keysym_tests;
mod lend;
#[cfg(test)]
mod lend_live_tests;
#[cfg(test)]
mod lend_tests;
mod listed;
#[cfg(test)]
mod listed_tests;
mod local;
#[cfg(test)]
mod local_tests;
mod mapping;
#[cfg(test)]
mod mapping_tests;
mod mark;
#[cfg(test)]
mod mark_live_tests;
#[cfg(test)]
mod mark_tests;
mod mimeapps;
#[cfg(test)]
mod mimeapps_tests;
mod offers;
mod one;
mod open;
#[cfg(test)]
mod open_launch_tests;
#[cfg(test)]
mod open_tests;
mod over;
mod overlay;
#[cfg(test)]
mod overlay_tests;
mod own_desktop;
mod pane;
mod person;
#[cfg(test)]
mod person_tests;
mod pixels;
#[cfg(test)]
mod pixels_tests;
#[cfg(test)]
mod place_tests;
mod platform;
#[cfg(test)]
mod platform_act_tests;
#[cfg(test)]
mod platform_element_tests;
#[cfg(test)]
mod platform_read_tests;
#[cfg(test)]
mod platform_tests;
mod point_element;
#[cfg(test)]
mod point_element_tests;
mod point_look;
#[cfg(test)]
mod point_look_tests;
mod point_shows;
#[cfg(test)]
mod point_shows_tests;
#[cfg(test)]
mod pointer_live_tests;
mod popup;
#[cfg(test)]
mod primary_live_tests;
mod process;
#[cfg(test)]
mod process_tests;
mod said;
#[cfg(test)]
mod said_tests;
mod select;
#[cfg(test)]
mod settle_live_tests;
mod stacking;
#[cfg(test)]
mod stacking_tests;
#[cfg(test)]
mod stand_in_tests;
mod table;
#[cfg(test)]
mod table_tests;
#[cfg(test)]
mod toolkit_act_live_tests;
#[cfg(test)]
mod toolkit_gtk4_live_tests;
#[cfg(test)]
mod toolkit_live_tests;
mod tree;
#[cfg(test)]
mod tree_one_tests;
#[cfg(test)]
mod tree_tests;
mod typing;
#[cfg(test)]
mod typing_group_tests;
#[cfg(test)]
mod typing_live_tests;
#[cfg(test)]
mod typing_tests;
mod watch;
#[cfg(test)]
mod watch_tests;
#[cfg(test)]
mod web_tests;
mod web_window;
#[cfg(test)]
mod web_window_tests;
mod window_control;
#[cfg(test)]
mod window_control_still_tests;
#[cfg(test)]
mod window_control_tests;
#[cfg(test)]
mod window_control_wm_tests;
mod window_gravity;
#[cfg(test)]
mod window_gravity_tests;
#[cfg(test)]
mod window_lines_tests;
mod window_list;
#[cfg(test)]
mod window_list_live_tests;
#[cfg(test)]
mod window_list_tests;
mod window_request;
#[cfg(test)]
mod window_request_settle_tests;
#[cfg(test)]
mod window_request_tests;
mod window_state;
#[cfg(test)]
mod window_state_tests;
mod x11;
#[cfg(test)]
mod x11_tests;
mod xdg;
#[cfg(test)]
mod xdg_tests;
mod xinput;
mod xwayland;
#[cfg(test)]
mod xwayland_tests;

pub use a11y_bus::{Accessibility, accessibility};
pub use acting::{Acting, acting};
pub use ask_hidden::ask_hidden;
pub use key_store::KeyStore;
pub use own_desktop::installed as own_desktop;
pub use platform::LinuxPlatform;
pub use x11::{NoDisplay, display_server};
