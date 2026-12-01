//! Agent sessions - lists the sessions each agent already has for a repo, read from where that
//! agent stores them on disk.
//!
//! A task resource remembers the session id its agent was started with, but that id stops
//! meaning anything when the user switches sessions inside the agent or the agent never
//! persisted it. This is the way back: list what the agents actually have on disk, so a
//! task can be attached to one of them.

mod on_disk;
mod open_now;
mod traces;

pub use on_disk::list_for_session;
pub use open_now::OpenSessions;
pub use traces::read_session_trace;

use serde::{Deserialize, Serialize};

use crate::api::AgentKind;

/// One session an agent has on disk, as the attach modal lists it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AgentSessionView {
    pub agent: AgentKind,
    /// The id the agent itself resumes the session by.
    pub id: String,
    pub title: String,
    pub updated_at_unix: u64,
}

/// The home directory agents keep their sessions under. `None` for an account with none.
pub(crate) fn home_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(std::path::PathBuf::from)
}
