//! The Linux platform, on an X11 desktop. So far it only lists: the windows
//! the window manager manages, the running apps that own one, and the
//! displays. Reading a window, acting on one, input, capture, the question
//! to the person and the watch on a key all answer `unsupported`.
//!
//! It speaks the X11 protocol itself, over the Unix socket of the display
//! `DISPLAY` names, which is one of this computer or is refused, and asks
//! the server only: no request here waits on an app. offhand makes
//! no window of its own on Linux yet, so no window is left out as its own.
//! Off Linux the crate is empty.

#![cfg(target_os = "linux")]

mod app_list;
#[cfg(test)]
mod app_list_tests;
mod display_list;
#[cfg(test)]
mod display_list_tests;
mod display_name;
#[cfg(test)]
mod display_name_tests;
mod listed;
#[cfg(test)]
mod listed_tests;
mod local;
#[cfg(test)]
mod local_tests;
mod platform;
#[cfg(test)]
mod platform_tests;
mod process;
#[cfg(test)]
mod process_tests;
mod window_list;
#[cfg(test)]
mod window_list_tests;
mod x11;
#[cfg(test)]
mod x11_tests;

pub use platform::LinuxPlatform;
pub use x11::{NoDisplay, display_server};
