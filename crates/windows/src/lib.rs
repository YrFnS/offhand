//! The Windows platform: lists the open windows, reads one window's element
//! tree and acts on its elements, all through UI Automation, and asks the
//! person at the machine a question in a window of its own. It also watches
//! one key of the person's keyboard, by looking and never by posting input, and
//! takes a picture of one window or one display through GDI, and posts the
//! mouse and keyboard input of drive mode. It lists the running apps and
//! the displays too, and opens an app, a folder or an address through the
//! shell. While a batch may post input it watches the mouse and the
//! keyboard for input that is not its own, and keeps the moment of it and
//! nothing else (see `person`). A platform can be made for a desktop of its
//! own instead, where it starts desktop apps and acts on them out of the
//! person's sight (see `own_desktop`), and where a click, text and a
//! key go to one window as messages (see `post`). It moves, resizes,
//! minimizes, maximizes and restores a window, and asks Windows to bring
//! one to the front (see `window_control`). Off Windows the crate is
//! empty.

#![cfg(windows)]

mod act;
#[cfg(test)]
mod act_tests;
pub mod ahead;
#[cfg(test)]
mod ahead_tests;
mod app_list;
#[cfg(test)]
mod app_list_tests;
mod apps_kept;
#[cfg(test)]
mod apps_kept_tests;
mod ask_hidden;
mod behind;
#[cfg(test)]
mod behind_tests;
mod cache;
mod capture;
#[cfg(test)]
mod capture_tests;
mod classic;
#[cfg(test)]
mod classic_tests;
mod clipboard;
#[cfg(test)]
mod clipboard_tests;
mod com;
mod combo_list;
mod credentials;
#[cfg(test)]
mod credentials_tests;
mod dates;
mod dialog;
#[cfg(test)]
mod dialog_tests;
mod display_list;
#[cfg(test)]
mod display_list_tests;
mod dpi;
mod drawn;
mod elevation;
#[cfg(test)]
mod elevation_tests;
mod ending;
#[cfg(test)]
mod ending_tests;
mod entropy;
mod frame;
#[cfg(test)]
mod frame_tests;
mod handles;
#[cfg(test)]
mod handles_tests;
mod input;
#[cfg(test)]
mod input_tests;
mod keys_taken;
#[cfg(test)]
mod keys_taken_tests;
mod listed;
#[cfg(test)]
mod listed_tests;
mod mapping;
#[cfg(test)]
mod mapping_list_tests;
#[cfg(test)]
mod mapping_tests;
mod modifiers;
#[cfg(test)]
mod modifiers_tests;
mod open;
#[cfg(test)]
mod open_tests;
mod own_desktop;
#[cfg(test)]
mod own_desktop_tests;
mod own_open;
#[cfg(test)]
mod own_open_tests;
mod page_dates;
#[cfg(test)]
mod page_dates_tests;
mod person;
#[cfg(test)]
mod person_tests;
mod person_thread;
#[cfg(test)]
mod person_thread_tests;
mod platform;
#[cfg(test)]
mod platform_tests;
mod post;
#[cfg(test)]
mod post_tests;
mod program;
#[cfg(test)]
mod program_tests;
mod range;
#[cfg(test)]
mod range_tests;
mod rights;
mod tree;
mod turn;
#[cfg(test)]
mod turn_tests;
mod until_modal;
#[cfg(test)]
mod until_modal_tests;
mod virtual_desktop;
#[cfg(test)]
mod virtual_desktop_tests;
mod watch;
#[cfg(test)]
mod watch_tests;
mod window_control;
#[cfg(test)]
mod window_control_tests;
mod window_list;
#[cfg(test)]
mod window_list_tests;

pub use ask_hidden::ask_hidden;
pub use credentials::KeyStore;
pub use elevation::elevated;
pub use entropy::random;
// For `tests/foreground/items`, which holds the list to what it measures.
#[doc(hidden)]
pub use behind::PRESSED_BEHIND;
pub use platform::WindowsPlatform;
