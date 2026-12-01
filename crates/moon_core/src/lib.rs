//! moon's core: the task board, the agents and shells working on it, the wire, the socket other
//! moons and shells reach a moon through, git and committing - everything moon does that has
//! no window. `moon` draws it with egui.

pub mod agent;
pub mod agent_conversation;
pub mod agent_programs;
pub mod agent_sessions;
pub mod api;
pub mod attention;
pub mod cli;
pub mod comments;
pub mod commit_suggestion;
pub mod committing;
pub mod git;
pub mod gpg;
pub mod harnesses;
pub mod instances;
pub mod moontasks;
pub mod moved_hunks;
pub mod sessions;
pub mod settings;
pub mod shell_locale;
pub mod shell_path;
pub mod shell_quoting;
pub mod terminal;
pub mod unix_users;
pub mod visualizations;

#[cfg(test)]
mod test_fixture;

/// The name moon is typed as, in what it prints and in what it tells its agents to type.
pub const PROGRAM: &str = "moon";

/// The variable `name` (a `MOONTASKS_*` one), or its `MOONREVIEW_*` name from before moon was
/// moontasks, which agents started by an older moon still have.
pub fn moon_env_var_os(name: &str) -> Option<std::ffi::OsString> {
    std::env::var_os(name)
        .or_else(|| std::env::var_os(name.replacen("MOONTASKS_", "MOONREVIEW_", 1)))
}

/// The first argument that makes `moon` run as minerve, with minerve's own arguments after it.
pub const MINERVE_SUBCOMMAND: &str = "__minerve";

/// The executable `moon __minerve` is run from: this one. A test runs from
/// `target/<profile>/deps`, where the `moon` built beside it is.
pub fn minerve_executable() -> std::io::Result<std::path::PathBuf> {
    let exe = std::env::current_exe()?;
    if cfg!(any(test, feature = "test-support")) {
        let beside = exe
            .parent()
            .and_then(std::path::Path::parent)
            .map(|dir| dir.join("moon"));
        return beside.ok_or_else(|| std::io::Error::other("the test binary has no target folder"));
    }
    Ok(exe)
}
