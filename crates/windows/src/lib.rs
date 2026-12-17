//! The Windows platform: lists the open windows and reads one window's
//! element tree through UI Automation. Off Windows the crate is empty.

#![cfg(windows)]

mod cache;
mod com;
mod mapping;
#[cfg(test)]
mod mapping_tests;
mod platform;
mod tree;
mod window_list;
#[cfg(test)]
mod window_list_tests;

pub use platform::WindowsPlatform;
