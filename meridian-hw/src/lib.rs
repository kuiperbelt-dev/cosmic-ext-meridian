//! Hardware behind [`meridian_core`]'s traits: monitors over DDC/CI and colorimeters
//! through Argyll's `spotread`.

#![cfg_attr(not(test), warn(clippy::print_stderr, clippy::print_stdout))]

#[macro_use]
mod fl;

pub mod argyll;
pub mod eye;
pub mod fake;
pub mod hardware;
pub mod monitor;
pub mod patch;
pub mod progress;
pub mod recovery;
pub mod session;
pub mod setup;
pub mod spotread;
pub mod store;
pub mod tint;
pub mod unfinished;
pub mod window;
pub mod words;

/// What the app's windows are called to the desktop.
pub const APP_ID: &str = "dev.kuiperbelt.Meridian";

/// An error whose text is a sentence for the user. Every other error of a run goes to the log, and the window
/// says in its own words what was not done.
#[derive(Debug)]
pub struct Plain(pub String);

impl std::fmt::Display for Plain {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Plain {}
