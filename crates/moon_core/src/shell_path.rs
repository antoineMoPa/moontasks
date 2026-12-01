//! Shell PATH - resolves the PATH used to find and start the tools the user installed: the
//! coding agents, and `ag` for finding files by name.
//!
//! A window opened from a desktop launcher is started by the OS, not by a shell, so it inherits
//! a bare PATH - on macOS `/usr/bin:/bin:/usr/sbin:/sbin`. What the user installed lives in
//! `~/.local/bin`, `/opt/homebrew/bin` and the like, which only their shell profile puts on
//! PATH, so from a launcher every agent reads as missing and the board offers none.
//!
//! Their login shell is what knows where those are, so it is asked once for its PATH and that
//! is the PATH both the availability checks and the processes use.

use std::{env, process::Command, sync::OnceLock};

use anyhow::Result;

/// Whether `program` is run from moon itself rather than looked for: Minerve is built in, as
/// `moon __minerve`.
pub fn runs_bundled(program: &str) -> bool {
    program == "minerve"
}

/// The shell the user's account is set up with, which is the one that reads their profile.
pub fn login_shell() -> String {
    env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string())
}

/// The PATH a login shell of this user has, resolved once for the life of the process.
pub fn installed_tools_path() -> &'static str {
    static PATH: OnceLock<String> = OnceLock::new();
    PATH.get_or_init(|| login_shell_path().unwrap_or_else(|| env::var("PATH").unwrap_or_default()))
}

/// `program`, one of those tools, to be run with [`installed_tools_path`].
pub fn installed_tool(program: &str) -> Result<Command> {
    if runs_bundled(program) {
        let mut command = Command::new(crate::minerve_executable()?);
        command
            .arg(crate::MINERVE_SUBCOMMAND)
            .env("PATH", installed_tools_path());
        return Ok(command);
    }
    let mut command = Command::new(program);
    command.env("PATH", installed_tools_path());
    Ok(command)
}

/// Run the login shell for its PATH. `None` when it cannot be run or says nothing, which is
/// the case for a shell whose profile is broken - the process PATH is the answer then.
fn login_shell_path() -> Option<String> {
    let output = Command::new(login_shell())
        .args(["-lc", "printf %s \"$PATH\""])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }

    let path = String::from_utf8(output.stdout).ok()?;
    let path = path.trim().to_string();
    (!path.is_empty()).then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tool is the program itself, found where this user's login shell finds it.
    #[test]
    fn a_tool_is_the_program_on_this_users_login_path() {
        let command = installed_tool("ag").expect("expected a command");

        assert_eq!(command.get_program(), "ag");
        assert_eq!(command.get_args().count(), 0);
        let path = command
            .get_envs()
            .find(|(name, _)| *name == "PATH")
            .and_then(|(_, path)| path);
        assert_eq!(path, Some(std::ffi::OsStr::new(installed_tools_path())));
    }
}
