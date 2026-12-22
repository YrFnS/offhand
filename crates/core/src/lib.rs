//! OS-free core of offhand: command grammar, safety gate, config and output.

#![forbid(unsafe_code)]

pub mod actions;
pub mod agents;
pub mod brain;
pub mod config;
pub mod desktop;
pub mod error;
pub mod modes;
pub mod output;
pub mod perception;
pub mod platform;
pub mod safety;
pub mod session;
pub mod text;
