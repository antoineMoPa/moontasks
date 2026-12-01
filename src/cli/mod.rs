//! The command line: which command was asked for, and which frame a window opens on.

mod args;
mod command;
mod frame;
mod launch;
mod open;
// The commands that need no window are moon_core's - see `moon_core::cli`.
pub(crate) use moon_core::cli::{agent, mcp, tasks, wire};
#[cfg(test)]
mod agent_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod wire_tests;

/// What bare `moon` prints, which the docs screenshot of a shell shows.
#[cfg(test)]
pub(crate) use command::help_text as moon_help_text;
pub(crate) use command::run;
use command::{MoonCommand, help_text_for};
pub(crate) use frame::FRAMES;
pub use frame::Frame;
pub(crate) use frame::{FRAME_ENV, NEW_WINDOW_FRAMES, PROGRAM};
